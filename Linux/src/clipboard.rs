pub fn copy_text(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let mut copied = false;
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        if clipboard.set_text(text.to_string()).is_ok() {
            copied = true;
        }
    }
    if command_exists("xclip") && pipe_to("xclip", &["-selection", "clipboard"], text) {
        return true;
    }
    if copied {
        return true;
    }
    if command_exists("wl-copy") {
        return pipe_to("wl-copy", &[], text);
    }
    if command_exists("xclip") {
        return pipe_to("xclip", &["-selection", "clipboard"], text);
    }
    false
}

fn command_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| dir.join(name).is_file())
        })
        .unwrap_or(false)
}

fn pipe_to(cmd: &str, args: &[&str], text: &str) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = match Command::new(cmd).args(args).stdin(Stdio::piped()).spawn() {
        Ok(child) => child,
        Err(_) => return false,
    };
    if let Some(stdin) = child.stdin.as_mut() {
        if stdin.write_all(text.as_bytes()).is_err() {
            return false;
        }
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}
