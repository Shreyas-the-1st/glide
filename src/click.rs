//! Lets Hyprland tell Glide when the left button goes down and up.
use signal_hook::{consts::{SIGUSR1, SIGUSR2}, low_level::register};
use std::{process::Command, sync::atomic::{AtomicBool, Ordering::SeqCst}};

static CLICKED: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);

fn hypr(lua: &str) {
    let _ = Command::new("hyprctl").args(["eval", lua]).output();
}

pub fn start() {
    // SIGUSR1 means "pressed", SIGUSR2 means "released"
    // safe: the handlers only flip atomic flags
    unsafe {
        register(SIGUSR1, || {
            CLICKED.store(true, SeqCst);
            HELD.store(true, SeqCst);
        })
        .expect("signal");
        register(SIGUSR2, || HELD.store(false, SeqCst)).expect("signal");
    }
    // non_consuming: the click still reaches the window underneath
    hypr(r#"hl.bind("mouse:272", hl.dsp.exec_cmd("pkill -USR1 -x overlay"), { non_consuming = true })"#);
    hypr(r#"hl.bind("mouse:272", hl.dsp.exec_cmd("pkill -USR2 -x overlay"), { non_consuming = true, release = true })"#);
}

pub fn stop() {
    hypr(r#"hl.unbind("mouse:272")"#);
}

/// True once for each new press.
pub fn clicked() -> bool {
    CLICKED.swap(false, SeqCst)
}

pub fn held() -> bool {
    HELD.load(SeqCst)
}
