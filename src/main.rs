//! A see-through, click-through layer that draws the gliding glass cursor (Hyprland).
#![allow(dead_code)]

#[path = "glide.rs"]
mod glide;
#[path = "shape.rs"]
mod shape;
#[path = "extras.rs"]
mod extras;
#[path = "hover.rs"]
mod hover;
#[path = "click.rs"]
mod click;
#[path = "hide.rs"]
mod hide;

use glide::{Glide, Input, feel};
use shape::{Artist, GLASS, Look, ORIGIN, SIZE};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::{env, io::{Read, Write}, os::unix::net::UnixStream, time::Instant};
use tiny_skia::Pixmap;
use wayland_client::{Connection, QueueHandle, globals::registry_queue_init, protocol::{wl_output, wl_shm, wl_surface}};

const SHARP: u32 = 2; // draw at double resolution for high-DPI screens

/// Ask Hyprland where the mouse is.
fn mouse() -> Option<(f64, f64)> {
    let path = format!("{}/hypr/{}/.socket.sock", env::var("XDG_RUNTIME_DIR").ok()?, env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?);
    let mut socket = UnixStream::connect(path).ok()?;
    socket.write_all(b"cursorpos").ok()?;
    let mut reply = String::new();
    socket.read_to_string(&mut reply).ok()?;
    let (x, y) = reply.trim().split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

struct App {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    glide: Glide,
    artist: Artist,
    start: Instant,
    last: Instant,
    exit: bool,
    extras: extras::Extras,
}

impl App {
    fn draw(&mut self, qh: &QueueHandle<Self>) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64();
        self.last = now;
        let (x, y) = mouse().unwrap_or((self.glide.x.x, self.glide.y.x));
        let size = self.extras.update((x, y), dt);
        let input = Input { x, y, clicked: click::clicked(), held: click::held(), shape: hover::current(), scale: 1.0, calm: false, size, dark: false };
        self.glide.step(&input, &feel(1, GLASS, true, 1.0), dt);

        // draw the cursor into a small picture
        let side = SIZE as u32 * SHARP;
        let mut picture = Pixmap::new(side, side).unwrap();
        let origin = ORIGIN * SHARP as f32;
        let look = Look { material: GLASS, scale: SHARP as f32, time: self.start.elapsed().as_secs_f32(), behind: None, corner: (0.0, 0.0) };
        self.artist.draw(&mut picture.as_mut(), &self.glide, (origin, origin), &look);

        self.extras.finish(&mut picture, (self.glide.x.x, self.glide.y.x), origin, SHARP as f32);

        // hand the picture to Wayland (it wants blue and red swapped)
        let (buffer, canvas) = self.pool.create_buffer(side as i32, side as i32, side as i32 * 4, wl_shm::Format::Argb8888).expect("buffer");
        for (out, p) in canvas.chunks_exact_mut(4).zip(picture.data().chunks_exact(4)) {
            out.copy_from_slice(&[p[2], p[1], p[0], p[3]]);
        }

        // move the little window so the arrow tip sits at the gliding position
        let left = (self.glide.x.x - ORIGIN as f64).round() as i32;
        let top = (self.glide.y.x - ORIGIN as f64).round() as i32;
        self.layer.set_margin(top, 0, 0, left);
        let surface = self.layer.wl_surface();
        surface.set_buffer_scale(SHARP as i32);
        surface.damage_buffer(0, 0, side as i32, side as i32);
        surface.frame(qh, surface.clone()); // call us again next frame
        buffer.attach_to(surface).expect("attach");
        self.layer.commit();
    }
}

impl CompositorHandler for App {
    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        self.draw(qh);
    }
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }
    fn configure(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        self.draw(qh);
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_layer!(App);
delegate_registry!(App);

fn main() {
    // `glide bigger` and friends just pass the word on
    if let Some(command) = env::args().nth(1) {
        extras::send(&command);
        return;
    }
    let connection = Connection::connect_to_env().expect("no Wayland session");
    let (globals, mut queue) = registry_queue_init(&connection).unwrap();
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("no compositor");
    let layers = LayerShell::bind(&globals, &qh).expect("no layer shell");
    let shm = Shm::bind(&globals, &qh).expect("no shared memory");

    let surface = compositor.create_surface(&qh);
    let layer = layers.create_layer_surface(&qh, surface, Layer::Overlay, Some("glide"), None);
    layer.set_anchor(Anchor::TOP | Anchor::LEFT);
    layer.set_size(SIZE as u32, SIZE as u32);
    layer.set_exclusive_zone(-1); // ignore bars like Waybar
    // an empty input area means every click passes through to what is underneath
    let nothing = Region::new(&compositor).unwrap();
    layer.wl_surface().set_input_region(Some(nothing.wl_region()));
    layer.commit();

    let (x, y) = mouse().expect("could not ask Hyprland for the mouse position");
    let pool = SlotPool::new((SIZE as usize * SHARP as usize).pow(2) * 4, &shm).unwrap();
    let mut app = App {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        shm,
        pool,
        layer,
        glide: Glide::new(x, y),
        artist: Artist::new(),
        start: Instant::now(),
        last: Instant::now(),
        exit: false,
        extras: extras::Extras::new(),
    };
    hover::start();
    click::start();
    hide::start();
    extras::start();
    while !app.exit {
        queue.blocking_dispatch(&mut app).unwrap();
    }
    hide::restore();
}
