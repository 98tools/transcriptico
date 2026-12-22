use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::desktop::CreateSessionOptions;
use atspi::connection::AccessibilityConnection;
use atspi::proxy::device_event_controller::{
    DeviceEvent, DeviceEventControllerProxy, EventListenerMode, EventType, KeyDefinition,
};
use atspi::zbus;
use crossbeam_channel::Sender;
use futures_lite::StreamExt;
use std::sync::atomic::{AtomicBool, Ordering};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, ModMask, Window};
use x11rb::protocol::Event;

pub const DICTATE_TRIGGER: &str = "CTRL+ALT+space";
pub const DICTATE_LABEL: &str = "Ctrl+Alt+Space";

const ESCAPE_KEYSYM: i32 = 0xff1b;
const ESCAPE_X_KEYCODE: u8 = 9;
const LISTENER_PATH: &str = "/org/transcriptico/EscapeListener";

#[derive(Clone, Copy, Debug)]
pub enum HotkeyEvt {
    Toggle,
    Escape,
}

static DICTATING: AtomicBool = AtomicBool::new(false);

pub fn set_dictating(active: bool) {
    DICTATING.store(active, Ordering::SeqCst);
}

pub fn spawn(tx: Sender<HotkeyEvt>) {
    let escape_tx = tx.clone();
    std::thread::Builder::new()
        .name("transcriptico-hotkey".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("hotkey runtime");
            runtime.block_on(run(tx));
        })
        .expect("hotkey thread");
    std::thread::Builder::new()
        .name("transcriptico-escape".into())
        .spawn(move || watch_escape(escape_tx))
        .expect("escape thread");
}

async fn run(tx: Sender<HotkeyEvt>) {
    register_app().await;
    loop {
        if let Err(err) = bind_session(&tx).await {
            eprintln!("global shortcut: {err}");
            let wait = if err.contains("refused") { 30 } else { 4 };
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
        }
    }
}

async fn register_app() {
    match crate::startup::APP_ID.try_into() {
        Ok(id) => {
            if let Err(err) = ashpd::register_host_app(id).await {
                eprintln!("host app registration: {err}");
            }
        }
        Err(err) => eprintln!("host app id: {err}"),
    }
}

async fn bind_session(tx: &Sender<HotkeyEvt>) -> Result<(), String> {
    let proxy = GlobalShortcuts::new()
        .await
        .map_err(|e| format!("portal unavailable: {e}"))?;
    let session = proxy
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(|e| format!("session: {e}"))?;

    let shortcuts = vec![NewShortcut::new("dictate", "Start or finish dictation")
        .preferred_trigger(Some(DICTATE_TRIGGER))];

    let bound = proxy
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await
        .map_err(|e| format!("bind: {e}"))?
        .response()
        .map_err(|e| format!("bind refused: {e}"))?;
    for shortcut in bound.shortcuts() {
        eprintln!(
            "bound {} as {}",
            shortcut.id(),
            shortcut.trigger_description()
        );
    }

    let mut activated = proxy
        .receive_activated()
        .await
        .map_err(|e| format!("listen: {e}"))?;
    loop {
        tokio::select! {
            next = activated.next() => {
                let Some(event_msg) = next else {
                    return Err("shortcut session ended".into());
                };
                if event_msg.shortcut_id() == "dictate" {
                    let _ = tx.send(HotkeyEvt::Toggle);
                }
            }
        }
    }
}

fn watch_escape(tx: Sender<HotkeyEvt>) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("escape runtime");
    runtime.block_on(async move {
        let a11y = AccessibilityConnection::new().await.ok();
        if let Some(a11y) = a11y.as_ref() {
            let listener = EscapeListener { tx: tx.clone() };
            let _ = a11y
                .connection()
                .object_server()
                .at(LISTENER_PATH, listener)
                .await;
        }
        let mut registered = false;
        let mut grabbed = false;
        let x11 = XGrab::connect();
        loop {
            let want = DICTATING.load(Ordering::SeqCst);
            if want && !registered {
                registered = register_escape(a11y.as_ref()).await;
            }
            if !want && registered {
                deregister_escape(a11y.as_ref()).await;
                registered = false;
            }
            if let Some(grab) = x11.as_ref() {
                if want && !grabbed {
                    grabbed = grab.grab();
                }
                if !want && grabbed {
                    grab.ungrab();
                    grabbed = false;
                }
                if grabbed && grab.escape_pressed() {
                    let _ = tx.send(HotkeyEvt::Escape);
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
    });
}

struct EscapeListener {
    tx: Sender<HotkeyEvt>,
}

#[zbus::interface(name = "org.a11y.atspi.DeviceEventListener")]
impl EscapeListener {
    fn notify_event(&self, event: DeviceEvent<'_>) -> bool {
        if !DICTATING.load(Ordering::SeqCst) {
            return false;
        }
        let escape = event.id == ESCAPE_KEYSYM
            || event.hw_code == i32::from(ESCAPE_X_KEYCODE)
            || event.event_string.eq_ignore_ascii_case("escape");
        if escape && event.event_type == EventType::KeyPressed {
            let _ = self.tx.send(HotkeyEvt::Escape);
            return true;
        }
        false
    }
}

async fn register_escape(a11y: Option<&AccessibilityConnection>) -> bool {
    let Some(a11y) = a11y else {
        return false;
    };
    let Ok(controller) = DeviceEventControllerProxy::new(a11y.connection()).await else {
        return false;
    };
    let keys = [KeyDefinition {
        keycode: 0,
        keysym: ESCAPE_KEYSYM,
        keystring: "Escape",
        unused: 0,
    }];
    let mode = EventListenerMode {
        synchronous: true,
        preemptive: true,
        global: true,
    };
    let Ok(path) = zbus::zvariant::ObjectPath::try_from(LISTENER_PATH) else {
        return false;
    };
    controller
        .register_keystroke_listener(
            &path,
            &keys,
            0,
            &[EventType::KeyPressed, EventType::KeyReleased],
            &mode,
        )
        .await
        .unwrap_or(false)
}

async fn deregister_escape(a11y: Option<&AccessibilityConnection>) {
    let Some(a11y) = a11y else {
        return;
    };
    let Ok(controller) = DeviceEventControllerProxy::new(a11y.connection()).await else {
        return;
    };
    let keys = [KeyDefinition {
        keycode: 0,
        keysym: ESCAPE_KEYSYM,
        keystring: "Escape",
        unused: 0,
    }];
    let Ok(path) = zbus::zvariant::ObjectPath::try_from(LISTENER_PATH) else {
        return;
    };
    let _ = controller
        .deregister_keystroke_listener(&path, &keys, 0, EventType::KeyPressed)
        .await;
}

struct XGrab {
    conn: x11rb::rust_connection::RustConnection,
    root: Window,
}

impl XGrab {
    fn connect() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        Some(Self { conn, root })
    }

    fn grab(&self) -> bool {
        let mods = [
            ModMask::default(),
            ModMask::LOCK,
            ModMask::M2,
            ModMask::LOCK | ModMask::M2,
        ];
        let mut ok = false;
        for modifiers in mods {
            if self
                .conn
                .grab_key(
                    false,
                    self.root,
                    modifiers,
                    ESCAPE_X_KEYCODE,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .is_ok()
            {
                ok = true;
            }
        }
        let _ = self.conn.flush();
        ok
    }

    fn ungrab(&self) {
        let mods = [
            ModMask::default(),
            ModMask::LOCK,
            ModMask::M2,
            ModMask::LOCK | ModMask::M2,
        ];
        for modifiers in mods {
            let _ = self.conn.ungrab_key(ESCAPE_X_KEYCODE, self.root, modifiers);
        }
        let _ = self.conn.flush();
    }

    fn escape_pressed(&self) -> bool {
        let mut pressed = false;
        while let Ok(Some(event)) = self.conn.poll_for_event() {
            if let Event::KeyPress(key) = event {
                if key.detail == ESCAPE_X_KEYCODE {
                    pressed = true;
                }
            }
        }
        pressed
    }
}
