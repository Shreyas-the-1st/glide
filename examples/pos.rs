use std::{env, io::{Read, Write}, os::unix::net::UnixStream, thread, time::Duration};

fn main() -> std::io::Result<()> {
    // Hyprland listens for questions on a local "socket" file
    let runtime = env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR not set");
    let id = env::var("HYPRLAND_INSTANCE_SIGNATURE").expect("is Hyprland running?");
    let path = format!("{runtime}/hypr/{id}/.socket.sock");

    loop {
        let mut socket = UnixStream::connect(&path)?;
        socket.write_all(b"cursorpos")?; // ask
        let mut reply = String::new();
        socket.read_to_string(&mut reply)?; // read the answer
        println!("{}", reply.trim());
        thread::sleep(Duration::from_millis(100));
    }
}
