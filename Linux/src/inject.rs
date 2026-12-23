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

impl Target {
    pub fn same_field(&self, other: &Target) -> bool {
        if self.pid == 0 || self.pid != other.pid {
            return false;
        }
        match (self.object.as_ref(), other.object.as_ref()) {
            (Some(left), Some(right)) => {
                left.name_as_str() == right.name_as_str() && left.path_as_str() == right.path_as_str()
            }
            _ => !self.id.is_empty() && self.id == other.id,
        }
    }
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
    last_window: Option<u32>,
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
            last_window: None,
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
    if crate::x11win::active_pid() == Some(std::process::id()) {
        return true;
    }
    probe_cached_focus()
        .map(|t| t.pid == std::process::id())
        .unwrap_or(false)
}

pub fn focused_target() -> Option<Target> {
    probe_cached_focus().filter(|t| !is_ours(t))
}

fn is_ours(target: &Target) -> bool {
    target.pid == std::process::id()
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
        if !is_ours(target) {
            guard.last_focus = Some(target.clone());
        }
    }
    if crate::x11win::active_pid().is_some_and(|pid| pid != std::process::id()) {
        if let Some(window) = crate::x11win::active_window() {
            guard.last_window = Some(window);
        }
    }
}

pub fn keep_target_focused(target: &Target) {
    if !foreground_is_ours() {
        return;
    }
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    if let Ok(mut last) = LAST.lock() {
        if last.is_some_and(|at| at.elapsed() < Duration::from_millis(250)) {
            return;
        }
        *last = Some(Instant::now());
    }
    let window = injector().lock().ok().and_then(|guard| guard.last_window);
    if let Some(window) = window {
        crate::x11win::activate_window(window);
    }
    if target.id.is_empty() {
        return;
    }
    if let Ok(mut guard) = injector().lock() {
        guard.last_focus = Some(target.clone());
        let Injector { runtime, a11y, .. } = &mut *guard;
        let _ = runtime.block_on(grab_focus(a11y.as_ref(), target));
    }
}

pub fn restore_target(target: &Target) {
    let window = injector().lock().ok().and_then(|guard| guard.last_window);
    if let Some(window) = window {
        crate::x11win::activate_window(window);
    }
    if target.id.is_empty() {
        std::thread::sleep(Duration::from_millis(40));
        return;
    }
    if let Ok(mut guard) = injector().lock() {
        guard.last_focus = Some(target.clone());
        let Injector { runtime, a11y, .. } = &mut *guard;
        let _ = runtime.block_on(grab_focus(a11y.as_ref(), target));
        std::thread::sleep(Duration::from_millis(40));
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
    if text.is_empty() {
        return;
    }
    prepare_target();
    if try_atspi_delete_text(text) {
        return;
    }
    let n = text.chars().filter(|c| *c != '\r').count();
    let _ = ensure_keyboard();
    let _ = with_portal(|runtime, portal| {
        runtime.block_on(async {
            for _ in 0..n {
                tap_keycode(portal, 14).await?;
            }
            Ok::<(), String>(())
        })
    });
    let _ = try_atspi_delete_text(text);
}

pub fn replace_inserted(old: &str, new: &str) {
    if old == new {
        return;
    }
    if !old.is_empty() {
        delete_inserted(old);
        if target_text().is_some_and(|current| current.ends_with(old)) {
            delete_inserted(old);
        }
        // If the old dictation is still in the box, typing the new transcript
        // would leave both copies on screen.
        if target_text().is_some_and(|current| current.ends_with(old)) {
            return;
        }
    }
    if !new.is_empty() {
        if target_text().is_some_and(|current| current.ends_with(new)) {
            return;
        }
        type_text(new);
    }
}

pub fn type_text(text: &str) {
    if text.is_empty() {
        return;
    }
    prepare_target();
    let before = target_text();
    if try_atspi_insert(text) {
        return;
    }
    let _ = ensure_keyboard();
    // Paste inserts the whole Unicode string, so Arabic and other scripts
    // arrive in logical order in the target text box.
    if paste_text(text) && inserted_since(before.as_deref(), text) {
        return;
    }
    let _ = with_portal(|runtime, portal| {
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
}

fn prepare_target() {
    let target = injector()
        .lock()
        .ok()
        .and_then(|guard| guard.last_focus.clone())
        .unwrap_or_else(Target::empty);
    restore_target(&target);
}

fn paste_text(text: &str) -> bool {
    let previous = arboard::Clipboard::new()
        .ok()
        .and_then(|mut c| c.get_text().ok());
    if !crate::clipboard::copy_text(text) {
        return false;
    }
    let pasted = with_portal(|runtime, portal| {
        runtime.block_on(async {
            tap_combo(portal, 29, 47).await?;
            Ok::<(), String>(())
        })
    });
    if let Some(prev) = previous {
        std::thread::sleep(Duration::from_millis(80));
        let _ = crate::clipboard::copy_text(&prev);
    }
    pasted.is_ok()
}

fn try_atspi_insert(text: &str) -> bool {
    let Ok(mut guard) = injector().lock() else {
        return false;
    };
    let Injector {
        runtime,
        a11y,
        last_focus,
        ..
    } = &mut *guard;
    let target = last_focus.clone();
    if runtime.block_on(insert_atspi(a11y.as_ref(), target.as_ref(), text)) {
        return true;
    }
    if runtime
        .block_on(read_target_text(a11y.as_ref(), target.as_ref()))
        .is_some_and(|current| current.contains(text))
    {
        return true;
    }
    let found = runtime.block_on(probe_focus(a11y.as_ref()));
    if let Some(found) = found {
        if !is_ours(&found) {
            if target.as_ref().is_some_and(|prev| prev.same_field(&found)) {
                return false;
            }
            *last_focus = Some(found.clone());
            return runtime.block_on(insert_atspi(a11y.as_ref(), Some(&found), text));
        }
    }
    false
}

fn target_text() -> Option<String> {
    let Ok(mut guard) = injector().lock() else {
        return None;
    };
    let Injector {
        runtime,
        a11y,
        last_focus,
        ..
    } = &mut *guard;
    let target = last_focus.clone();
    runtime.block_on(read_target_text(a11y.as_ref(), target.as_ref()))
}

fn inserted_since(before: Option<&str>, text: &str) -> bool {
    let Some(after) = target_text() else {
        return false;
    };
    after.contains(text) || before.is_some_and(|before| after != before)
}

fn try_atspi_delete_text(text: &str) -> bool {
    let Ok(mut guard) = injector().lock() else {
        return false;
    };
    let Injector {
        runtime,
        a11y,
        last_focus,
        ..
    } = &mut *guard;
    let target = last_focus.clone();
    if runtime.block_on(delete_atspi_text(a11y.as_ref(), target.as_ref(), text)) {
        return true;
    }
    let found = runtime.block_on(probe_focus(a11y.as_ref()));
    if let Some(found) = found {
        if !is_ours(&found) {
            *last_focus = Some(found.clone());
            return runtime.block_on(delete_atspi_text(a11y.as_ref(), Some(&found), text));
        }
    }
    false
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
    let active_pid = crate::x11win::active_pid();
    let mut fallback = None;
    for app in apps {
        let pid = process_id(a11y, app.name_as_str()).await.unwrap_or(0);
        if pid == std::process::id() {
            continue;
        }
        if let Ok(node) = accessible(a11y, &app).await {
            if let Ok(name) = node.name().await {
                if name.eq_ignore_ascii_case("transcriptico") {
                    continue;
                }
            }
        }
        if let Some(found) = find_focused(a11y, app.clone(), pid, 0).await {
            return Some(found);
        }
        if active_pid == Some(pid) {
            fallback = find_text(a11y, app, pid, 0).await;
        }
    }
    fallback
}

async fn find_text(
    a11y: &AccessibilityConnection,
    object: ObjectRefOwned,
    pid: u32,
    depth: usize,
) -> Option<Target> {
    if depth > 18 {
        return None;
    }
    let node = accessible(a11y, &object).await.ok()?;
    if let Ok(role) = node.get_role().await {
        if is_text_role(role) {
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
        if let Some(found) = Box::pin(find_text(a11y, child, pid, depth + 1)).await {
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
    let focused = node
        .get_state()
        .await
        .map(|states| states.contains(atspi::State::Focused))
        .unwrap_or(false);
    let role = node.get_role().await.ok();
    if focused && role.is_some_and(is_text_role) {
        let name = object.name_as_str().unwrap_or("").to_string();
        let path = object.path_as_str().to_string();
        return Some(Target {
            id: format!("{name}{path}"),
            pid,
            object: Some(object),
        });
    }
    let children = node.get_children().await.unwrap_or_default();
    for child in children.into_iter().take(80) {
        if let Some(found) = Box::pin(find_focused(a11y, child, pid, depth + 1)).await {
            return Some(found);
        }
    }
    None
}

fn is_text_role(role: atspi::Role) -> bool {
    matches!(
        role,
        atspi::Role::Text
            | atspi::Role::Entry
            | atspi::Role::PasswordText
            | atspi::Role::DocumentText
            | atspi::Role::DocumentWeb
            | atspi::Role::DocumentEmail
            | atspi::Role::Terminal
            | atspi::Role::Paragraph
            | atspi::Role::Editbar
    )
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
    let Ok(builder) = EditableTextProxy::builder(a11y.connection()).destination(dest.clone()) else {
        return false;
    };
    let Ok(builder) = builder.path(path.clone()) else {
        return false;
    };
    let Ok(editable) = builder.build().await else {
        return false;
    };
    let text_proxy = TextProxy::builder(a11y.connection())
        .destination(dest)
        .ok()
        .and_then(|builder| builder.path(path).ok());
    let text_proxy = match text_proxy {
        Some(builder) => builder.build().await.ok(),
        None => None,
    };
    let before = if let Some(proxy) = text_proxy.as_ref() {
        let count = proxy.character_count().await.unwrap_or(0);
        proxy.get_text(0, count).await.unwrap_or_default()
    } else {
        String::new()
    };
    let caret = if let Some(proxy) = text_proxy.as_ref() {
        proxy.caret_offset().await.unwrap_or(0)
    } else {
        0
    };
    // AT-SPI insert length is the UTF-8 byte length. A character count reports
    // success for Arabic and writes nothing.
    let length = text.len() as i32;
    if !editable.insert_text(caret, text, length).await.unwrap_or(false) {
        return false;
    }
    let Some(proxy) = text_proxy.as_ref() else {
        return true;
    };
    // GTK can report the insert before the accessible text updates. A single
    // early read looks like a failed insert and a retry would type the sentence twice.
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(25)).await;
        let count = proxy.character_count().await.unwrap_or(0);
        let after = proxy.get_text(0, count).await.unwrap_or_default();
        if after.contains(text) || after != before {
            return true;
        }
    }
    false
}

async fn read_target_text(
    a11y: Option<&AccessibilityConnection>,
    target: Option<&Target>,
) -> Option<String> {
    let a11y = a11y?;
    let object = target?.object.as_ref()?;
    let proxy = accessible(a11y, object).await.ok()?;
    let dest = proxy.inner().destination().to_owned();
    let path = proxy.inner().path().to_owned();
    let builder = TextProxy::builder(a11y.connection()).destination(dest).ok()?;
    let text_proxy = builder.path(path).ok()?.build().await.ok()?;
    let count = text_proxy.character_count().await.unwrap_or(0);
    text_proxy.get_text(0, count).await.ok()
}

async fn delete_atspi_text(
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
    let Ok(builder) = EditableTextProxy::builder(a11y.connection()).destination(dest.clone()) else {
        return false;
    };
    let Ok(builder) = builder.path(path.clone()) else {
        return false;
    };
    let Ok(editable) = builder.build().await else {
        return false;
    };
    let Ok(text_builder) = TextProxy::builder(a11y.connection()).destination(dest) else {
        return false;
    };
    let Ok(text_builder) = text_builder.path(path) else {
        return false;
    };
    let Ok(text_proxy) = text_builder.build().await else {
        return false;
    };
    let count = text_proxy.character_count().await.unwrap_or(0);
    let before = text_proxy.get_text(0, count).await.unwrap_or_default();
    let inserted = text.replace('\r', "");
    let inserted_chars = inserted.chars().count() as i32;
    if inserted_chars == 0 {
        return true;
    }
    let (start, end) = if before.ends_with(&inserted) {
        let end = before.chars().count() as i32;
        (end - inserted_chars, end)
    } else {
        let caret = text_proxy.caret_offset().await.unwrap_or(count);
        ((caret - inserted_chars).max(0), caret)
    };
    if start >= end {
        return false;
    }
    if !editable.delete_text(start, end).await.unwrap_or(false) {
        return false;
    }
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(25)).await;
        let after_count = text_proxy.character_count().await.unwrap_or(0);
        let after = text_proxy.get_text(0, after_count).await.unwrap_or_default();
        if after != before && !after.ends_with(&inserted) {
            return true;
        }
    }
    false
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
