mod awake;
mod hud;
mod media;
mod motion;
mod mouse;
mod overlay;
mod permission;
mod ring;
mod scroll_mark;
mod separate;
mod server;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use qrcode::QrCode;
use qrcode::render::svg;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS, EventLoopWindowTargetExtMacOS};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

use awake::KeepAwake;
use hud::Hud;
use mouse::Drawing;
use overlay::Overlay;
use ring::Ring;
use scroll_mark::ScrollMark;
use server::Server;

const PORT: u16 = 8787;
const SETUP_CHECK: Duration = Duration::from_secs(1);
/// Counted down in the window after a phone connects.
const CLOSE_SECONDS: u64 = 5;
const SCROLL_LINGER: Duration = Duration::from_millis(160);
const HUD_TIME: Duration = Duration::from_millis(1100);
const IDLE_CHECK: Duration = Duration::from_secs(15);

fn with_tokens(page: &str) -> String {
    page.replace("/* tokens */", include_str!("tokens.css"))
}

fn load_token() -> io::Result<String> {
    let home = std::env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?;
    let folder = PathBuf::from(home).join("Library/Application Support/phone-trackpad");
    let path = folder.join("token");
    if let Ok(token) = fs::read_to_string(&path)
        && token.len() == 32
    {
        return Ok(token);
    }
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    fs::create_dir_all(folder)?;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?
        .write_all(token.as_bytes())?;
    Ok(token)
}

fn local_address() -> Option<String> {
    let mut found: Vec<_> = if_addrs::get_if_addrs()
        .ok()?
        .into_iter()
        .filter(|i| i.name.starts_with("en") && i.ip().is_ipv4() && !i.is_link_local())
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found.first().map(|i| i.ip().to_string())
}

fn qr_svg(url: &str) -> String {
    QrCode::new(url)
        .map(|code| {
            code.render::<svg::Color>()
                .min_dimensions(240, 240)
                .dark_color(svg::Color("currentColor"))
                .light_color(svg::Color("none"))
                .build()
        })
        .unwrap_or_default()
}

enum Wake {
    Draw(Drawing),
    ClientsChanged,
    PageReady,
    Quit,
}

#[derive(PartialEq)]
struct State {
    url: Option<String>,
    trusted: bool,
    clients: usize,
}

impl State {
    fn read(server: &Server, token: &str) -> Self {
        Self {
            url: local_address().map(|ip| format!("http://{ip}:{PORT}/#{token}")),
            trusted: permission::granted(),
            clients: server.clients(),
        }
    }

    fn script(&self) -> String {
        let state = serde_json::json!({
            "qr": self.url.as_deref().map(qr_svg),
            "trusted": self.trusted,
            "clients": self.clients,
        });
        format!("render({state})")
    }
}

fn main() {
    let mut event_loop = EventLoopBuilder::<Wake>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let proxy = event_loop.create_proxy();
    let cursor_proxy = event_loop.create_proxy();
    let server = load_token().and_then(|token| {
        let notify = move || {
            let _ = proxy.send_event(Wake::ClientsChanged);
        };
        let screen = Box::new(move |drawing| {
            let _ = cursor_proxy.send_event(Wake::Draw(drawing));
        });
        Server::start(PORT, token.clone(), notify, screen).map(|server| (server, token))
    });

    let window = WindowBuilder::new()
        .with_title("Phone Trackpad")
        .with_inner_size(LogicalSize::new(340.0, 460.0))
        .with_resizable(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("create window");
    let proxy = event_loop.create_proxy();
    let webview = WebViewBuilder::new()
        .with_html(with_tokens(include_str!("window.html")))
        .with_ipc_handler(move |request| match request.body().as_str() {
            "permission" => permission::request(),
            "quit" => {
                let _ = proxy.send_event(Wake::Quit);
            }
            "ready" => {
                let _ = proxy.send_event(Wake::PageReady);
            }
            _ => {}
        })
        .build(&window)
        .expect("create webview");

    let mut overlay: Option<Overlay> = None;
    let mut hud: Option<Hud> = None;
    let mut hide_hud_at: Option<Instant> = None;
    let mut ring: Option<Ring> = None;
    let mut hide_ring_at: Option<Instant> = None;
    let mut scroll_mark: Option<ScrollMark> = None;
    let mut hide_scroll_at: Option<Instant> = None;
    let mut close_at: Option<Instant> = None;
    let mut shown: Option<State> = None;
    let mut page_ready = false;
    let mut awake: Option<KeepAwake> = None;
    let mut next_check = Instant::now();

    // Started at login, the window only appears when it has something to ask or report.
    let background = std::env::args().any(|arg| arg == "--background");
    let mut open_window = !background || server.is_err() || !permission::granted();

    event_loop.run(move |event, target, control_flow| {
        if open_window {
            open_window = false;
            if close_at.take().is_some() {
                let _ = webview.evaluate_script("countdown(0)");
            }
            target.set_activation_policy_at_runtime(ActivationPolicy::Regular);
            window.set_visible(true);
            window.set_focus();
        }
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                close_at = Some(Instant::now());
            }
            Event::Reopen { .. } => {
                open_window = true;
                *control_flow = ControlFlow::Poll;
                return;
            }
            Event::UserEvent(Wake::Quit) => {
                *control_flow = ControlFlow::Exit;
                return;
            }
            Event::UserEvent(Wake::PageReady) => {
                page_ready = true;
                next_check = Instant::now();
            }
            Event::UserEvent(Wake::Draw(Drawing::Cursor(Some((look, x, y))))) => {
                overlay.get_or_insert_with(Overlay::new).show(look, x, y);
            }
            Event::UserEvent(Wake::Draw(Drawing::Scroll(speed, x, y))) => {
                scroll_mark
                    .get_or_insert_with(ScrollMark::new)
                    .show(speed, x, y);
                hide_scroll_at = Some(Instant::now() + SCROLL_LINGER);
            }
            Event::UserEvent(Wake::Draw(Drawing::Effect(effect, x, y))) => {
                let fades = ring.get_or_insert_with(Ring::new).show(effect, x, y);
                hide_ring_at =
                    fades.then(|| Instant::now() + Duration::from_secs_f64(ring::SECONDS));
            }
            Event::UserEvent(Wake::Draw(Drawing::Label(label, x, y))) => {
                hud.get_or_insert_with(Hud::new).show(label, x, y);
                hide_hud_at = Some(Instant::now() + HUD_TIME);
            }
            Event::UserEvent(Wake::Draw(Drawing::Cursor(None))) => {
                if let Some(overlay) = &overlay {
                    overlay.hide();
                }
            }
            Event::UserEvent(Wake::ClientsChanged) => next_check = Instant::now(),
            _ => {}
        }

        if hide_hud_at.is_some_and(|at| Instant::now() >= at) {
            hide_hud_at = None;
            if let Some(hud) = &hud {
                hud.hide();
            }
        }
        if hide_ring_at.is_some_and(|at| Instant::now() >= at) {
            hide_ring_at = None;
            if let Some(ring) = &ring {
                ring.hide();
            }
        }
        if hide_scroll_at.is_some_and(|at| Instant::now() >= at) {
            hide_scroll_at = None;
            if let Some(mark) = &scroll_mark {
                mark.hide();
            }
        }
        if close_at.is_some_and(|at| Instant::now() >= at) {
            close_at = None;
            window.set_visible(false);
            target.set_activation_policy_at_runtime(ActivationPolicy::Accessory);
        }
        let wait_until = |check: Instant| {
            let timers = [hide_hud_at, hide_ring_at, hide_scroll_at, close_at]
                .into_iter()
                .flatten();
            ControlFlow::WaitUntil(timers.fold(check, Instant::min))
        };

        if !page_ready {
            *control_flow = ControlFlow::Wait;
            return;
        }
        if Instant::now() < next_check {
            *control_flow = wait_until(next_check);
            return;
        }

        let (server, token) = match &server {
            Ok(running) => running,
            Err(error) => {
                let state = serde_json::json!({ "error": error.to_string() });
                let _ = webview.evaluate_script(&format!("render({state})"));
                next_check = Instant::now() + Duration::from_secs(3600);
                *control_flow = wait_until(next_check);
                return;
            }
        };
        let state = State::read(server, token);
        next_check = Instant::now()
            + if state.trusted {
                IDLE_CHECK
            } else {
                SETUP_CHECK
            };
        *control_flow = wait_until(next_check);

        if (state.clients > 0) != awake.is_some() {
            awake = (state.clients > 0).then(KeepAwake::new);
            close_at = (state.clients > 0 && state.trusted)
                .then(|| Instant::now() + Duration::from_secs(CLOSE_SECONDS));
        }
        if shown.as_ref() != Some(&state) {
            let _ = webview.evaluate_script(&state.script());
            shown = Some(state);
        }
        if let Some(at) = close_at {
            let _ = webview.evaluate_script(&format!("countdown({CLOSE_SECONDS})"));
            *control_flow = ControlFlow::WaitUntil(at);
        }
    });
}
