use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::desktop::CreateSessionOptions;
use crossbeam_channel::Sender;
use futures_lite::StreamExt;
use std::sync::atomic::{AtomicBool, Ordering};

pub const DICTATE_TRIGGER: &str = "CTRL+ALT+space";
pub const DICTATE_LABEL: &str = "Ctrl+Alt+Space";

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
}

async fn run(tx: Sender<HotkeyEvt>) {
    register_app().await;
    loop {
        if let Err(err) = bind_session(&tx).await {
            eprintln!("global shortcut: {err}");
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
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
    let dictating = DICTATING.load(Ordering::SeqCst);
    let proxy = GlobalShortcuts::new()
        .await
        .map_err(|e| format!("portal unavailable: {e}"))?;
    let session = proxy
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(|e| format!("session: {e}"))?;

    let mut shortcuts = vec![NewShortcut::new("dictate", "Start or finish dictation")
        .preferred_trigger(Some(DICTATE_TRIGGER))];
    if dictating {
        shortcuts.push(
            NewShortcut::new("cancel", "Cancel dictation").preferred_trigger(Some("Escape")),
        );
    }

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
        if DICTATING.load(Ordering::SeqCst) != dictating {
            return Ok(());
        }
        tokio::select! {
            next = activated.next() => {
                let Some(event_msg) = next else {
                    return Err("shortcut session ended".into());
                };
                match event_msg.shortcut_id() {
                    "dictate" => {
                        let _ = tx.send(HotkeyEvt::Toggle);
                    }
                    "cancel" if DICTATING.load(Ordering::SeqCst) => {
                        let _ = tx.send(HotkeyEvt::Escape);
                    }
                    _ => {}
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(40)) => {}
        }
    }
}
