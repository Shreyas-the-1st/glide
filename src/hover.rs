//! Listens to Hyprland for the cursor shape reported by our plugin.
use crate::shape::*;
use std::{env, io::{BufRead, BufReader}, os::unix::net::UnixStream, process::Command, sync::atomic::{AtomicUsize, Ordering::Relaxed}, thread};

static CURRENT: AtomicUsize = AtomicUsize::new(ARROW);

fn pick(name: &str) -> usize {
    match name {
        "pointer" => HAND,
        "text" | "vertical-text" => TEXT,
        "wait" | "progress" => LOADER,
        "ew-resize" | "col-resize" | "e-resize" | "w-resize" | "left_side" | "right_side" => RESIZE_WE,
        "ns-resize" | "row-resize" | "n-resize" | "s-resize" | "top_side" | "bottom_side" => RESIZE_NS,
        "nwse-resize" | "nw-resize" | "se-resize" | "top_left_corner" | "bottom_right_corner" => RESIZE_NWSE,
        "nesw-resize" | "ne-resize" | "sw-resize" | "top_right_corner" | "bottom_left_corner" => RESIZE_NESW,
        "zoom-in" => ZOOM_IN,
        "zoom-out" => ZOOM_OUT,
        "move" | "all-scroll" => MOVE,
        "not-allowed" | "no-drop" => NO,
        "crosshair" => CROSS,
        "help" => HELP,
        "grab" => OPEN,
        "grabbing" => GRAB,
        _ => ARROW,
    }
}

pub fn start() {
    let path = format!("{}/hypr/{}/.socket2.sock", env::var("XDG_RUNTIME_DIR").unwrap_or_default(), env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default());
    let events = UnixStream::connect(path).expect("could not listen to Hyprland");
    thread::spawn(move || {
        for line in BufReader::new(events).lines().map_while(Result::ok) {
            if let Some(name) = line.strip_prefix("cursorshape>>") {
                CURRENT.store(pick(name), Relaxed);
            }
        }
    });
    // load the plugin; harmless if it is already loaded
    let plugin = concat!(env!("CARGO_MANIFEST_DIR"), "/plugin/glide-shape.so");
    let _ = Command::new("hyprctl").args(["plugin", "load", plugin]).output();
}

pub fn current() -> usize {
    CURRENT.load(Relaxed)
}
