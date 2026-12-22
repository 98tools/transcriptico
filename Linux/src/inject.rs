use crate::config::app_data_dir;
use ashpd::desktop::remote_desktop::{
    DeviceType, KeyState, NotifyKeyboardKeycodeOptions, NotifyKeyboardKeysymOptions, RemoteDesktop,
    SelectDevicesOptions, StartOptions,
};
use ashpd::desktop::{CreateSessionOptions, PersistMode, Session};
use atspi::connection::AccessibilityConnection;
use atspi::proxy::accessible::AccessibleProxy;
use atspi::proxy::component::ComponentProxy;
use atspi::proxy::editable_text::EditableTextProxy;
use atspi::proxy::text::TextProxy;
use atspi::ObjectRefOwned;
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: String,
    pub pid: u32,
    pub object: Option<ObjectRefOwned>,
}

struct PortalSession {
    proxy: RemoteDesktop,
    session: Session<RemoteDesktop>,
}

struct Injector {
    runtime: tokio::runtime::Runtime,
    portal: Option<PortalSession>,
    a11y: Option<AccessibilityConnection>,
    last_focus: Option<Target>,
    cached_focus: Option<Target>,
    cached_at: Instant,
}

static INJECTOR: OnceLock<Mutex<Injector>> = OnceLock::new();
static FOCUS_POLLER: Once = Once::new();

fn injector() -> &'static Mutex<Injector> {
    INJECTOR.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .expect("inject runtime");
        let a11y = runtime.block_on(async { AccessibilityConnection::new().await.ok() });
        Mutex::new(Injector {
            runtime,
            portal: None,
            a11y,
            last_focus: None,
            cached_focus: None,
            cached_at: Instant::now() - Duration::from_secs(1),
        })
    })
}

pub fn remember_target() -> Target {
    refresh_focus_cache();
    focused_target().unwrap_or(Target {
        id: String::new(),
        pid: 0,
        object: None,
    })
}

pub fn foreground_is_ours() -> bool {
    probe_cached_focus()
        .map(|t| t.pid == std::process::id())
        .unwrap_or(false)
}

pub fn focused_target() -> Option<Target> {
    probe_cached_focus().filter(|t| t.pid != std::process::id())
}

fn start_focus_poller() {
    FOCUS_POLLER.call_once(|| {
        let _ = injector();
        let _ = std::thread::Builder::new()
            .name("transcriptico-focus".into())
            .spawn(|| loop {
                refresh_focus_cache();
                std::thread::sleep(Duration::from_millis(150));
            });
    });
}

fn probe_cached_focus() -> Option<Target> {
    start_focus_poller();
    injector().lock().ok()?.cached_focus.clone()
}

fn refresh_focus_cache() {
    let Ok(mut guard) = injector().lock() else {
        return;
    };
    if guard.cached_at.elapsed() < Duration::from_millis(80) {
        return;
    }
    let found = {
        let Injector { runtime, a11y, .. } = &mut *guard;
        runtime.block_on(probe_focus(a11y.as_ref()))
    };
    guard.cached_at = Instant::now();
    guard.cached_focus = found.clone();
    if let Some(target) = &found {
        if target.pid != std::process::id() {
            guard.last_focus = Some(target.clone());
        }
    }
}

pub fn restore_target(target: &Target) {
    if target.id.is_empty() {
        return;
    }
    if let Ok(mut guard) = injector().lock() {
        let Injector { runtime, a11y, .. } = &mut *guard;
        let _ = runtime.block_on(grab_focus(a11y.as_ref(), target));
        std::thread::sleep(Duration::from_millis(30));
    }
}

pub fn ensure_keyboard() -> Result<(), String> {
    let mut guard = injector()
        .lock()
        .map_err(|_| "keyboard session lock failed".to_string())?;
    if guard.portal.is_some() {
        return Ok(());
    }
    let session = {
        let runtime = &guard.runtime;
        runtime.block_on(start_portal())?
    };
    guard.portal = Some(session);
    Ok(())
}

pub fn delete_inserted(text: &str) {
    let n = text.chars().filter(|c| *c != '\r').count();
    if n == 0 {
        return;
    }
    if try_atspi_delete(n) {
        return;
    }
    let _ = with_portal(|runtime, portal| {
        runtime.block_on(async {
            for _ in 0..n {
                tap_keycode(portal, 14).await?;
            }
            Ok::<(), String>(())
        })
    });
}

pub fn type_text(text: &str) {
    if text.is_empty() {
        return;
    }
    if try_atspi_insert(text) {
        return;
    }
    let _ = ensure_keyboard();
    let typed = with_portal(|runtime, portal| {
        runtime.block_on(async {
            for ch in text.chars() {
                if ch == '\r' {
                    continue;
                }
                if ch == '\n' {
                    tap_keysym(portal, 0xff0d).await?;
                    continue;
                }
                tap_keysym(portal, char_keysym(ch)).await?;
            }
            Ok::<(), String>(())
        })
    });
    if typed.is_err() {
        paste_text(text);
    }
}

fn paste_text(text: &str) {
    let previous = arboard::Clipboard::new()
        .ok()
        .and_then(|mut c| c.get_text().ok());
    if !crate::clipboard::copy_text(text) {
        return;
    }
    let _ = with_portal(|runtime, portal| {
        runtime.block_on(async {
            tap_combo(portal, 29, 47).await?;
            Ok::<(), String>(())
        })
    });
    if let Some(prev) = previous {
        std::thread::sleep(Duration::from_millis(40));
        let _ = crate::clipboard::copy_text(&prev);
    }
}

fn try_atspi_insert(text: &str) -> bool {
    let Ok(mut guard) = injector().lock() else {
        return false;
    };
    let Injector { runtime, a11y, last_focus, .. } = &mut *guard;
    let target = last_focus.clone();
    runtime.block_on(insert_atspi(a11y.as_ref(), target.as_ref(), text))
}

fn try_atspi_delete(count: usize) -> bool {
    let Ok(mut guard) = injector().lock() else {
        return false;
    };
    let Injector { runtime, a11y, last_focus, .. } = &mut *guard;
    let target = last_focus.clone();
    runtime.block_on(delete_atspi(a11y.as_ref(), target.as_ref(), count))
}

fn with_portal<T>(
    f: impl FnOnce(&tokio::runtime::Runtime, &PortalSession) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = injector()
        .lock()
        .map_err(|_| "keyboard session lock failed".to_string())?;
    if guard.portal.is_none() {
        let session = {
            let runtime = &guard.runtime;
            runtime.block_on(start_portal())?
        };
        guard.portal = Some(session);
    }
    let runtime = &guard.runtime;
    let portal = guard.portal.as_ref().unwrap();
    f(runtime, portal)
}

async fn start_portal() -> Result<PortalSession, String> {
    let _ = ashpd::register_host_app(crate::startup::APP_ID.try_into().map_err(|e| format!("{e}"))?).await;
    let proxy = RemoteDesktop::new()
        .await
        .map_err(|e| format!("Remote desktop portal unavailable: {e}"))?;
    let session = proxy
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(|e| format!("Could not start keyboard session: {e}"))?;
    let saved = load_restore_token();
    let opts = SelectDevicesOptions::default()
        .set_devices(DeviceType::KEYBOARD)
        .set_restore_token(saved.as_deref())
        .set_persist_mode(PersistMode::ExplicitlyRevoked);
    proxy
        .select_devices(&session, opts)
        .await
        .map_err(|e| format!("Keyboard permission failed: {e}"))?
        .response()
        .map_err(|e| format!("Keyboard permission was refused: {e}"))?;
    let response = proxy
        .start(&session, None, StartOptions::default())
        .await
        .map_err(|e| format!("Could not start keyboard access: {e}"))?
        .response()
        .map_err(|e| format!("Keyboard access was refused: {e}"))?;
    if let Some(token) = response.restore_token() {
        save_restore_token(token);
    }
    if !response.devices().contains(DeviceType::KEYBOARD) {
        return Err("Keyboard access was not granted".into());
    }
    Ok(PortalSession { proxy, session })
}

async fn tap_keysym(portal: &PortalSession, keysym: i32) -> Result<(), String> {
    portal
        .proxy
        .notify_keyboard_keysym(
            &portal.session,
            keysym,
            KeyState::Pressed,
            NotifyKeyboardKeysymOptions::default(),
        )
        .await
        .map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(4)).await;
    portal
        .proxy
        .notify_keyboard_keysym(
            &portal.session,
            keysym,
            KeyState::Released,
            NotifyKeyboardKeysymOptions::default(),
        )
        .await
        .map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(2)).await;
    Ok(())
}

async fn tap_keycode(portal: &PortalSession, code: i32) -> Result<(), String> {
    portal
        .proxy
        .notify_keyboard_keycode(
            &portal.session,
            code,
            KeyState::Pressed,
            NotifyKeyboardKeycodeOptions::default(),
        )
        .await
        .map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(4)).await;
    portal
        .proxy
        .notify_keyboard_keycode(
            &portal.session,
            code,
            KeyState::Released,
            NotifyKeyboardKeycodeOptions::default(),
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

async fn tap_combo(portal: &PortalSession, modifier: i32, key: i32) -> Result<(), String> {
    portal
        .proxy
        .notify_keyboard_keycode(
            &portal.session,
            modifier,
            KeyState::Pressed,
            NotifyKeyboardKeycodeOptions::default(),
        )
        .await
        .map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(8)).await;
    tap_keycode(portal, key).await?;
    portal
        .proxy
        .notify_keyboard_keycode(
            &portal.session,
            modifier,
            KeyState::Released,
            NotifyKeyboardKeycodeOptions::default(),
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn char_keysym(c: char) -> i32 {
    let cp = u32::from(c);
    let sym = match cp {
        0x0a | 0x0d => 0xff0d,
        0x09 => 0xff09,
        0x20..=0x7e | 0xa0..=0xff => cp,
        _ => 0x0100_0000 + cp,
    };
    i32::try_from(sym).unwrap_or(0)
}

async fn probe_focus(a11y: Option<&AccessibilityConnection>) -> Option<Target> {
    let a11y = a11y?;
    let root = a11y.root_accessible_on_registry().await.ok()?;
    let apps = root.get_children().await.ok()?;
    for app in apps {
        let pid = process_id(a11y, app.name_as_str()).await.unwrap_or(0);
        if let Some(found) = find_focused(a11y, app, pid, 0).await {
            return Some(found);
        }
    }
    None
}

async fn find_focused(
    a11y: &AccessibilityConnection,
    object: ObjectRefOwned,
    pid: u32,
    depth: usize,
) -> Option<Target> {
    if depth > 18 {
        return None;
    }
    let node = accessible(a11y, &object).await.ok()?;
    if let Ok(states) = node.get_state().await {
        if states.contains(atspi::State::Focused) {
            let name = object.name_as_str().unwrap_or("").to_string();
            let path = object.path_as_str().to_string();
            return Some(Target {
                id: format!("{name}{path}"),
                pid,
                object: Some(object),
            });
        }
    }
    let children = node.get_children().await.unwrap_or_default();
    for child in children.into_iter().take(80) {
        if let Some(found) = Box::pin(find_focused(a11y, child, pid, depth + 1)).await {
            return Some(found);
        }
    }
    None
}

async fn grab_focus(a11y: Option<&AccessibilityConnection>, target: &Target) -> Result<(), String> {
    let a11y = a11y.ok_or_else(|| "accessibility bus unavailable".to_string())?;
    let object = target
        .object
        .as_ref()
        .ok_or_else(|| "no remembered text box".to_string())?;
    let proxy = accessible(a11y, object)
        .await
        .map_err(|e| e.to_string())?;
    let component = ComponentProxy::builder(a11y.connection())
        .destination(proxy.inner().destination().to_owned())
        .map_err(|e| e.to_string())?
        .path(proxy.inner().path().to_owned())
        .map_err(|e| e.to_string())?
        .build()
        .await
        .map_err(|e| e.to_string())?;
    component.grab_focus().await.map_err(|e| e.to_string())?;
    Ok(())
}

async fn insert_atspi(
    a11y: Option<&AccessibilityConnection>,
    target: Option<&Target>,
    text: &str,
) -> bool {
    let Some(a11y) = a11y else {
        return false;
    };
    let Some(target) = target else {
        return false;
    };
    let Some(object) = target.object.as_ref() else {
        return false;
    };
    let Ok(proxy) = accessible(a11y, object).await else {
        return false;
    };
    let dest = proxy.inner().destination().to_owned();
    let path = proxy.inner().path().to_owned();
    let Ok(editable) = EditableTextProxy::builder(a11y.connection())
        .destination(dest.clone())
        .and_then(|b| b.path(path.clone()))
        .map_err(|_| ())
        .and_then(|_| Ok(()))
    else {
        return false;
    };
    let _ = editable;
    let Ok(builder) = EditableTextProxy::builder(a11y.connection()).destination(dest.clone()) else {
        return false;
    };
    let Ok(builder) = builder.path(path.clone()) else {
        return false;
    };
    let Ok(editable) = builder.build().await else {
        return false;
    };
    let caret = if let Ok(builder) = TextProxy::builder(a11y.connection()).destination(dest) {
        if let Ok(builder) = builder.path(path) {
            if let Ok(text_proxy) = builder.build().await {
                text_proxy.caret_offset().await.unwrap_or(0)
            } else {
                0
            }
        } else {
            0
        }
    } else {
        0
    };
    let length = text.chars().count() as i32;
    editable.insert_text(caret, text, length).await.unwrap_or(false)
}

async fn delete_atspi(
    a11y: Option<&AccessibilityConnection>,
    target: Option<&Target>,
    count: usize,
) -> bool {
    let Some(a11y) = a11y else {
        return false;
    };
    let Some(target) = target else {
        return false;
    };
    let Some(object) = target.object.as_ref() else {
        return false;
    };
    let Ok(proxy) = accessible(a11y, object).await else {
        return false;
    };
    let dest = proxy.inner().destination().to_owned();
    let path = proxy.inner().path().to_owned();
    let Ok(builder) = EditableTextProxy::builder(a11y.connection()).destination(dest.clone()) else {
        return false;
    };
    let Ok(builder) = builder.path(path.clone()) else {
        return false;
    };
    let Ok(editable) = builder.build().await else {
        return false;
    };
    let caret = if let Ok(builder) = TextProxy::builder(a11y.connection()).destination(dest) {
        if let Ok(builder) = builder.path(path) {
            if let Ok(text_proxy) = builder.build().await {
                text_proxy.caret_offset().await.unwrap_or(0)
            } else {
                0
            }
        } else {
            0
        }
    } else {
        0
    };
    let start = (caret - count as i32).max(0);
    editable.delete_text(start, caret).await.unwrap_or(false)
}

async fn accessible<'a>(
    a11y: &'a AccessibilityConnection,
    object: &ObjectRefOwned,
) -> Result<AccessibleProxy<'a>, String> {
    let name = object.name_as_str().ok_or_else(|| "missing bus name".to_string())?;
    AccessibleProxy::builder(a11y.connection())
        .destination(name.to_string())
        .map_err(|e| e.to_string())?
        .path(object.path_as_str().to_string())
        .map_err(|e| e.to_string())?
        .build()
        .await
        .map_err(|e| e.to_string())
}

async fn process_id(a11y: &AccessibilityConnection, bus: Option<&str>) -> Option<u32> {
    let bus = bus?;
    let dbus = atspi::zbus::fdo::DBusProxy::new(a11y.connection()).await.ok()?;
    dbus.get_connection_unix_process_id(bus.try_into().ok()?)
        .await
        .ok()
}

fn restore_token_path() -> std::path::PathBuf {
    app_data_dir().join("portal_restore_token")
}

fn load_restore_token() -> Option<String> {
    std::fs::read_to_string(restore_token_path())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn save_restore_token(token: &str) {
    let path = restore_token_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, token);
}

// silence unused import if ObjectRefOwned helpers differ
#[allow(dead_code)]
fn _keep() {
    let _ = std::any::type_name::<Mutex<Injector>>();
}
