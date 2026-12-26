use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Message, WebSocket, accept_with_config};

use crate::motion::Motion;
use crate::mouse::{Mode, Screen};
use crate::with_tokens;

static PAGE: LazyLock<String> = LazyLock::new(|| {
    with_tokens(include_str!("phone.html")).replace("/* awake */", include_str!("awake.b64"))
});
const TOUCHING_LIMIT: Duration = Duration::from_secs(6);
const RESTING_LIMIT: Duration = Duration::from_secs(75);

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Command {
    Auth { k: String },
    Move { x: f64, y: f64 },
    Scroll { x: f64, y: f64 },
    Fling { x: f64, y: f64 },
    Click { n: i64 },
    Space { k: String },
    Separate { on: bool },
    Pointer { on: bool },
    Show { k: Mode },
    Text { k: String },
    Key { k: String },
    Navigate { k: String },
    Media { k: String },
    Right,
    Down,
    Ready { on: bool },
    Up,
    Stop,
    Rest,
    Ping,
}

pub struct Server {
    token: String,
    commands: Sender<Command>,
    clients: AtomicUsize,
    on_change: Box<dyn Fn() + Send + Sync>,
}

impl Server {
    pub fn start(
        port: u16,
        token: String,
        on_change: impl Fn() + Send + Sync + 'static,
        screen: Screen,
    ) -> std::io::Result<Arc<Self>> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let (commands, inbox) = channel();
        thread::spawn(move || Motion::new(screen).run(inbox));
        let server = Arc::new(Self {
            token,
            commands,
            clients: AtomicUsize::new(0),
            on_change: Box::new(on_change),
        });
        let shared = server.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = shared.clone();
                thread::spawn(move || server.serve(stream));
            }
        });
        Ok(server)
    }

    pub fn clients(&self) -> usize {
        self.clients.load(Ordering::Relaxed)
    }

    fn serve(&self, stream: TcpStream) -> Option<()> {
        stream.set_read_timeout(Some(TOUCHING_LIMIT)).ok()?;
        stream.set_nodelay(true).ok()?;
        let mut head = [0; 8];
        let length = stream.peek(&mut head).ok()?;
        if &head[..length] != b"GET /ws " {
            return serve_page(stream);
        }

        let config = WebSocketConfig::default()
            .max_message_size(Some(4096))
            .max_frame_size(Some(4096));
        let mut socket = accept_with_config(stream, Some(config)).ok()?;
        match next_command(&mut socket)? {
            Command::Auth { k } if k == self.token => {}
            _ => return None,
        }
        socket.send(Message::text("ok")).ok()?;

        self.clients.fetch_add(1, Ordering::Relaxed);
        (self.on_change)();
        let _ = socket.get_ref().set_read_timeout(Some(RESTING_LIMIT));
        let mut ready = false;
        while let Some(command) = next_command(&mut socket) {
            let limit = match command {
                Command::Stop => Some(TOUCHING_LIMIT),
                Command::Rest => Some(RESTING_LIMIT),
                _ => None,
            };
            if limit.is_some() {
                let _ = socket.get_ref().set_read_timeout(limit);
            }
            match command {
                Command::Ready { on } => ready = on,
                Command::Up => ready = false,
                _ => {}
            }
            let _ = self.commands.send(command);
        }
        if self.clients.fetch_sub(1, Ordering::Relaxed) == 1 {
            let _ = self.commands.send(Command::Separate { on: false });
        }
        (self.on_change)();
        let _ = self.commands.send(Command::Up);
        if ready {
            let _ = self.commands.send(Command::Ready { on: false });
        }
        let _ = self.commands.send(Command::Pointer { on: false });
        let _ = self.commands.send(Command::Fling { x: 0.0, y: 0.0 });
        Some(())
    }
}

fn next_command(socket: &mut WebSocket<TcpStream>) -> Option<Command> {
    loop {
        match socket.read().ok()? {
            Message::Text(text) => return serde_json::from_str(&text).ok(),
            Message::Ping(_) | Message::Pong(_) => {}
            _ => return None,
        }
    }
}

fn serve_page(mut stream: TcpStream) -> Option<()> {
    let mut request = [0; 8192];
    let length = stream.read(&mut request).ok()?;
    let found = request[..length].starts_with(b"GET / ");
    let (status, body) = if found {
        ("200 OK", PAGE.as_str())
    } else {
        ("404 Not Found", "")
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()
}
