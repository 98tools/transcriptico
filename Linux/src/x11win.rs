use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::Mutex;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, PropMode, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

struct X11 {
    conn: RustConnection,
    root: Window,
}

static X11: Mutex<Option<X11>> = Mutex::new(None);

fn with_x11<T>(f: impl FnOnce(&X11) -> T) -> Option<T> {
    let mut slot = X11.lock().ok()?;
    if slot.is_none() {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        *slot = Some(X11 { conn, root });
    }
    slot.as_ref().map(f)
}

pub fn window_id(frame: &eframe::Frame) -> Option<u32> {
    let handle = frame.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window as u32),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

pub fn apply_focus_policy(frame: &eframe::Frame, overlay: bool) {
    let Some(window) = window_id(frame) else {
        return;
    };
    let _ = with_x11(|x11| {
        let hints = x11rb::properties::WmHints {
            input: Some(!overlay),
            initial_state: Some(x11rb::properties::WmHintsState::Normal),
            ..Default::default()
        };
        let _ = hints.set(&x11.conn, window);
        if overlay {
            set_atom_window_type(x11, window, b"_NET_WM_WINDOW_TYPE_UTILITY");
            set_cardinal(x11, window, b"_NET_WM_USER_TIME", 0);
        } else {
            set_atom_window_type(x11, window, b"_NET_WM_WINDOW_TYPE_NORMAL");
        }
        let _ = x11.conn.flush();
    });
}

pub fn active_pid() -> Option<u32> {
    with_x11(|x11| {
        let active = intern(x11, b"_NET_ACTIVE_WINDOW")?;
        let reply = x11
            .conn
            .get_property(false, x11.root, active, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let window = reply.value32()?.next()?;
        let pid_atom = intern(x11, b"_NET_WM_PID")?;
        let pid = x11
            .conn
            .get_property(false, window, pid_atom, AtomEnum::CARDINAL, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let value = pid.value32()?.next();
        value
    })
    .flatten()
}

pub fn active_window() -> Option<u32> {
    with_x11(|x11| {
        let active = intern(x11, b"_NET_ACTIVE_WINDOW")?;
        let reply = x11
            .conn
            .get_property(false, x11.root, active, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let value = reply.value32()?.next();
        value
    })
    .flatten()
}

pub fn activate_window(window: u32) {
    if window == 0 {
        return;
    }
    let _ = with_x11(|x11| {
        let Some(active) = intern(x11, b"_NET_ACTIVE_WINDOW") else {
            return;
        };
        let event = x11rb::protocol::xproto::ClientMessageEvent::new(
            32,
            window,
            active,
            [1, 0, 0, 0, 0],
        );
        let _ = x11.conn.send_event(
            false,
            x11.root,
            x11rb::protocol::xproto::EventMask::SUBSTRUCTURE_REDIRECT
                | x11rb::protocol::xproto::EventMask::SUBSTRUCTURE_NOTIFY,
            event,
        );
        let _ = x11.conn.set_input_focus(
            x11rb::protocol::xproto::InputFocus::PARENT,
            window,
            x11rb::CURRENT_TIME,
        );
        let _ = x11.conn.flush();
    });
}

fn intern(x11: &X11, name: &[u8]) -> Option<Atom> {
    Some(
        x11.conn
            .intern_atom(false, name)
            .ok()?
            .reply()
            .ok()?
            .atom,
    )
}

fn set_atom_window_type(x11: &X11, window: Window, type_name: &[u8]) {
    let Some(property) = intern(x11, b"_NET_WM_WINDOW_TYPE") else {
        return;
    };
    let Some(value) = intern(x11, type_name) else {
        return;
    };
    let _ = x11.conn.change_property32(
        PropMode::REPLACE,
        window,
        property,
        AtomEnum::ATOM,
        &[value],
    );
}

fn set_cardinal(x11: &X11, window: Window, name: &[u8], value: u32) {
    let Some(property) = intern(x11, name) else {
        return;
    };
    let _ = x11.conn.change_property32(
        PropMode::REPLACE,
        window,
        property,
        AtomEnum::CARDINAL,
        &[value],
    );
}
