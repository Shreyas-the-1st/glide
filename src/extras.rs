//! Keyboard shortcuts, idle breathing, full-screen fading and the real-position dot.
use std::{env, fs, io::{Read, Write}, os::unix::net::{UnixDatagram, UnixStream}, path::PathBuf, process::Command,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, thread, time::{Duration, Instant}};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

static ON: AtomicBool = AtomicBool::new(true);
static FULLSCREEN: AtomicBool = AtomicBool::new(false);
static SIZE_PERCENT: AtomicU32 = AtomicU32::new(14);

fn runtime(name: &str) -> String {
    format!("{}/{name}", env::var("XDG_RUNTIME_DIR").unwrap_or_default())
}

fn saved_size() -> PathBuf {
    PathBuf::from(env::var("HOME").unwrap_or_default()).join(".config/glide/size")
}

/// `glide toggle`, `glide bigger` and `glide smaller` talk to the running Glide.
pub fn send(command: &str) {
    let sent = UnixDatagram::unbound().and_then(|s| s.send_to(command.as_bytes(), runtime("glide.sock")));
    if sent.is_err() {
        eprintln!("glide is not running");
    }
}

const KEYS: [(&str, &str); 3] = [("CTRL + ALT + G", "toggle"), ("CTRL + ALT + equal", "bigger"), ("CTRL + ALT + minus", "smaller")];

fn hypr(lua: &str) {
    let _ = Command::new("hyprctl").args(["eval", lua]).output();
}

fn resize(step: i32) {
    let size = (SIZE_PERCENT.load(Relaxed) as i32 + step).clamp(8, 150) as u32;
    SIZE_PERCENT.store(size, Relaxed);
    let file = saved_size();
    let _ = fs::create_dir_all(file.parent().unwrap());
    let _ = fs::write(file, size.to_string());
}

fn fullscreen() -> Option<bool> {
    let id = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let mut socket = UnixStream::connect(runtime(&format!("hypr/{id}/.socket.sock"))).ok()?;
    socket.write_all(b"j/activewindow").ok()?;
    let mut reply = String::new();
    socket.read_to_string(&mut reply).ok()?;
    Some(reply.contains("\"fullscreen\": 2"))
}

pub fn start() {
    if let Some(size) = fs::read_to_string(saved_size()).ok().and_then(|s| s.trim().parse().ok()) {
        SIZE_PERCENT.store(size, Relaxed);
    }
    let path = runtime("glide.sock");
    let _ = fs::remove_file(&path);
    let socket = UnixDatagram::bind(path).expect("could not open the command socket");
    thread::spawn(move || {
        let mut buffer = [0u8; 16];
        while let Ok(n) = socket.recv(&mut buffer) {
            match &buffer[..n] {
                b"bigger" => resize(3),
                b"smaller" => resize(-3),
                b"toggle" => {
                    let on = !ON.fetch_xor(true, Relaxed);
                    crate::hide::set(on);
                }
                _ => {}
            }
        }
    });
    thread::spawn(|| loop {
        FULLSCREEN.store(fullscreen().unwrap_or(false), Relaxed);
        thread::sleep(Duration::from_millis(500));
    });
    let exe = env::current_exe().expect("own path");
    for (keys, command) in KEYS {
        hypr(&format!("hl.bind(\"{keys}\", hl.dsp.exec_cmd(\"{} {command}\"))", exe.display()));
    }
}

pub fn stop() {
    for (keys, _) in KEYS {
        hypr(&format!("hl.unbind(\"{keys}\")"));
    }
}

pub struct Extras {
    mouse: (f64, f64),
    moved: Instant,
    opacity: f32,
}

impl Extras {
    pub fn new() -> Self {
        Extras { mouse: (0.0, 0.0), moved: Instant::now(), opacity: 1.0 }
    }

    /// Takes note of the mouse and gives back the cursor size, breathing included.
    pub fn update(&mut self, mouse: (f64, f64), dt: f64) -> f64 {
        if mouse != self.mouse {
            self.mouse = mouse;
            self.moved = Instant::now();
        }
        let still = self.moved.elapsed().as_secs_f64();
        let hidden = !ON.load(Relaxed) || (FULLSCREEN.load(Relaxed) && still > 3.0);
        let target = if hidden { 0.0 } else { 1.0 };
        // fade over about a quarter of a second
        self.opacity += (target - self.opacity) * (dt as f32 * 12.0).min(1.0);
        SIZE_PERCENT.load(Relaxed) as f64 / 100.0 * (1.0 + 3.0 * crate::glide::breath(still))
    }

    /// Marks the exact spot while the cursor catches up, then applies the fade.
    pub fn finish(&self, picture: &mut Pixmap, tip: (f64, f64), origin: f32, sharp: f32) {
        let (dx, dy) = ((self.mouse.0 - tip.0) as f32, (self.mouse.1 - tip.1) as f32);
        if dx.hypot(dy) > f32::INFINITY {
            let (x, y) = (origin + dx * sharp, origin + dy * sharp);
            for (radius, shade) in [(3.0, 255), (2.0, 20)] {
                if let Some(circle) = PathBuilder::from_circle(x, y, radius * sharp) {
                    let mut paint = Paint::default();
                    paint.set_color_rgba8(shade, shade, shade, 230);
                    paint.anti_alias = true;
                    picture.fill_path(&circle, &paint, FillRule::Winding, Transform::identity(), None);
                }
            }
        }
        for byte in picture.data_mut() {
            *byte = (*byte as f32 * self.opacity) as u8;
        }
    }
}
