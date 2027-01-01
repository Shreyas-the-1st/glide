//! Hides Hyprland's own cursor while Glide runs, and brings it back afterwards.
use std::process::{self, Command};

pub fn set(invisible: bool) {
    let lua = format!("hl.config({{ cursor = {{ invisible = {invisible} }} }})");
    let done = Command::new("hyprctl").args(["eval", &lua]).output();
    // older configs do not understand `eval`, so fall back to `keyword`
    if !done.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "ok") {
        let value = if invisible { "true" } else { "false" };
        let _ = Command::new("hyprctl").args(["keyword", "cursor:invisible", value]).output();
    }
}

pub fn restore() {
    set(false);
    crate::click::stop();
    crate::extras::stop();
}

pub fn start() {
    // Ctrl+C, closing the terminal, or `kill`
    ctrlc::set_handler(|| {
        restore();
        process::exit(0);
    })
    .expect("could not watch for Ctrl+C");
    // if the program crashes
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        report(info);
    }));
    set(true);
}
