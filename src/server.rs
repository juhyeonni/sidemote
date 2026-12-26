use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tungstenite::accept_hdr_with_config;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::protocol::WebSocketConfig;

use crate::channel::Channel;
use crate::hud::Label;
use crate::lang::Words;
use crate::motion::Motion;
use crate::mouse::{Mode, Screen};
use crate::{fill, network, store};

static PAGE: LazyLock<String> = LazyLock::new(|| {
    fill(include_str!("phone.html"))
        .replace("/* awake */", include_str!("awake.b64"))
        .replace("/* noise */", include_str!("noise.min.js"))
});
const MAX_CONNECTIONS: usize = 24;
const SIGN_IN_LIMIT: Duration = Duration::from_secs(8);
const TOUCHING_LIMIT: Duration = Duration::from_secs(6);
const RESTING_LIMIT: Duration = Duration::from_secs(75);

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Command {
    Move {
        x: f64,
        y: f64,
    },
    Scroll {
        x: f64,
        y: f64,
    },
    Fling {
        x: f64,
        y: f64,
    },
    Click {
        n: i64,
    },
    Space {
        k: String,
    },
    Separate {
        on: bool,
    },
    Pointer {
        on: bool,
    },
    Show {
        k: Mode,
    },
    Text {
        k: String,
    },
    Key {
        k: String,
    },
    Navigate {
        k: String,
    },
    Zoom {
        z: f64,
    },
    ZoomEnd,
    SmartZoom,
    Media {
        k: String,
    },
    Right,
    Down,
    Ready {
        on: bool,
    },
    Up,
    Stop,
    Rest,
    Ping,
    #[serde(skip)]
    Connected(Label),
}

struct Device {
    name: Words,
    stream: TcpStream,
}

pub struct Server {
    token: Mutex<String>,
    commands: Sender<Command>,
    devices: Mutex<BTreeMap<usize, Device>>,
    next_id: AtomicUsize,
    open: AtomicUsize,
    on_change: Box<dyn Fn() + Send + Sync>,
}

impl Server {
    pub fn start(
        port: u16,
        token: String,
        on_change: impl Fn() + Send + Sync + 'static,
        screen: Screen,
    ) -> io::Result<Arc<Self>> {
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let (commands, inbox) = channel();
        thread::spawn(move || Motion::new(screen).run(inbox));
        let server = Arc::new(Self {
            token: Mutex::new(token),
            commands,
            devices: Mutex::default(),
            next_id: AtomicUsize::new(0),
            open: AtomicUsize::new(0),
            on_change: Box::new(on_change),
        });
        let shared = server.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    thread::sleep(Duration::from_millis(100));
                    continue;
                };
                if shared.open.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
                    continue;
                }
                shared.open.fetch_add(1, Ordering::Relaxed);
                let server = shared.clone();
                thread::spawn(move || {
                    // Other handles to the socket outlive this, so end it here.
                    let end = stream.try_clone();
                    server.serve(stream);
                    if let Ok(end) = end {
                        let _ = end.shutdown(Shutdown::Write);
                    }
                    server.open.fetch_sub(1, Ordering::Relaxed);
                });
            }
        });
        Ok(server)
    }

    pub fn token(&self) -> String {
        self.token.lock().unwrap().clone()
    }

    pub fn devices(&self) -> Vec<String> {
        let devices = self.devices.lock().unwrap();
        devices.values().map(Device::describe).collect()
    }

    /// Every phone has to scan the new code, and the connected ones are cut off now.
    pub fn renew_token(&self) -> io::Result<()> {
        let mut token = self.token.lock().unwrap();
        *token = store::new_token()?;
        for device in self.devices.lock().unwrap().values() {
            let _ = device.stream.shutdown(Shutdown::Both);
        }
        Ok(())
    }

    fn serve(&self, stream: TcpStream) -> Option<()> {
        let address = stream.local_addr().ok()?;
        if !network::is_allowed(address.ip()) {
            return None;
        }
        stream.set_read_timeout(Some(TOUCHING_LIMIT)).ok()?;
        stream.set_write_timeout(Some(TOUCHING_LIMIT)).ok()?;
        stream.set_nodelay(true).ok()?;
        let signed_in = Arc::new(AtomicBool::new(false));
        cut_off_unless(&signed_in, stream.try_clone().ok()?);

        let mut head = [0; 8];
        let length = stream.peek(&mut head).ok()?;
        if &head[..length] != b"GET /ws " {
            return serve_page(stream, address);
        }

        let handle = stream.try_clone().ok()?;
        let mut agent = String::new();
        let socket = accept_hdr_with_config(
            stream,
            |request: &Request, response: Response| {
                let header = |name| request.headers().get(name).and_then(|v| v.to_str().ok());
                agent = header("user-agent").unwrap_or_default().to_owned();
                // Browsers always say which site opens the socket. Only our own page may.
                match header("origin") {
                    Some(origin) if origin != format!("http://{address}") => {
                        let mut refusal = ErrorResponse::new(None);
                        *refusal.status_mut() = StatusCode::FORBIDDEN;
                        Err(refusal)
                    }
                    _ => Ok(response),
                }
            },
            Some(
                WebSocketConfig::default()
                    .max_message_size(Some(4096))
                    .max_frame_size(Some(4096)),
            ),
        )
        .ok()?;

        let code = self.token();
        let mut channel = Channel::open(socket, &code)?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (name, label) = identify(&agent);
        {
            // Held while registering, so that a renewed token cannot miss this phone.
            let token = self.token.lock().unwrap();
            if code != *token {
                return None;
            }
            let device = Device {
                name,
                stream: handle,
            };
            self.devices.lock().unwrap().insert(id, device);
        }
        signed_in.store(true, Ordering::Relaxed);
        if channel.send("ok").is_some() {
            let _ = self.commands.send(Command::Connected(label));
            (self.on_change)();
            self.obey(&mut channel);
        }
        let last = {
            let mut devices = self.devices.lock().unwrap();
            devices.remove(&id);
            devices.is_empty()
        };
        if last {
            let _ = self.commands.send(Command::Separate { on: false });
        }
        (self.on_change)();
        Some(())
    }

    fn obey(&self, channel: &mut Channel) {
        let _ = channel.stream().set_read_timeout(Some(RESTING_LIMIT));
        let mut ready = false;
        while let Some(message) = channel.read() {
            let Ok(command) = serde_json::from_slice(&message) else {
                break;
            };
            let limit = match command {
                Command::Stop => Some(TOUCHING_LIMIT),
                Command::Rest => Some(RESTING_LIMIT),
                _ => None,
            };
            if limit.is_some() {
                let _ = channel.stream().set_read_timeout(limit);
            }
            match command {
                Command::Ready { on } => ready = on,
                Command::Up => ready = false,
                _ => {}
            }
            let _ = self.commands.send(command);
        }
        let _ = self.commands.send(Command::Up);
        if ready {
            let _ = self.commands.send(Command::Ready { on: false });
        }
        let _ = self.commands.send(Command::ZoomEnd);
        let _ = self.commands.send(Command::Pointer { on: false });
        let _ = self.commands.send(Command::Fling { x: 0.0, y: 0.0 });
    }
}

impl Device {
    fn describe(&self) -> String {
        match self.stream.peer_addr() {
            Ok(address) => format!("{} · {}", self.name.get(), address.ip()),
            Err(_) => self.name.get().to_owned(),
        }
    }
}

fn identify(agent: &str) -> (Words, Label) {
    if agent.contains("iPhone") {
        (
            Words("iPhone", "iPhone", "iPhone"),
            Label(
                "iphone",
                Words("iPhone connected", "iPhone 연결됨", "iPhoneが接続しました"),
            ),
        )
    } else if agent.contains("iPad") {
        (
            Words("iPad", "iPad", "iPad"),
            Label(
                "ipad",
                Words("iPad connected", "iPad 연결됨", "iPadが接続しました"),
            ),
        )
    } else if agent.contains("Android") {
        (
            Words("Android", "Android", "Android"),
            Label(
                "candybarphone",
                Words(
                    "Android connected",
                    "Android 연결됨",
                    "Androidが接続しました",
                ),
            ),
        )
    } else {
        (
            Words("Another device", "다른 기기", "別のデバイス"),
            Label(
                "desktopcomputer",
                Words(
                    "Another device connected",
                    "다른 기기 연결됨",
                    "別のデバイスが接続しました",
                ),
            ),
        )
    }
}

/// Ends connections that dawdle before signing in. Read timeouts alone start over with every byte.
fn cut_off_unless(signed_in: &Arc<AtomicBool>, stream: TcpStream) {
    let signed_in = signed_in.clone();
    thread::spawn(move || {
        thread::sleep(SIGN_IN_LIMIT);
        if !signed_in.load(Ordering::Relaxed) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    });
}

fn serve_page(mut stream: TcpStream, address: SocketAddr) -> Option<()> {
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
         Cache-Control: no-store\r\nConnection: close\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; \
         style-src 'unsafe-inline'; media-src data:; connect-src ws://{address}; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\r\n{body}",
        body.len()
    )
    .ok()
}
