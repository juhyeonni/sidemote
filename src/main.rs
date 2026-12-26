mod awake;
mod channel;
mod hud;
mod lang;
mod media;
mod motion;
mod mouse;
mod network;
mod overlay;
mod permission;
mod ring;
mod scroll_mark;
mod separate;
mod server;
mod store;

use std::net::IpAddr;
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

/// Puts what both pages share into one of them.
fn fill(page: &str) -> String {
    page.replace("/* tokens */", include_str!("tokens.css"))
        .replace("/* text */", include_str!("text.js"))
}

/// The web view reports the languages of the app bundle, not of the Mac.
fn window_page() -> String {
    let language = format!("<html data-lang=\"{}\"", lang::code());
    fill(include_str!("window.html")).replacen("<html", &language, 1)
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
    AllowNetwork,
    RenewToken,
    Quit,
}

#[derive(PartialEq)]
struct State {
    url: Option<String>,
    trusted: bool,
    /// Whether phones may connect over the current network.
    allowed: bool,
    devices: Vec<String>,
}

impl State {
    fn read(server: &Server) -> Self {
        let address = network::local_address();
        Self {
            allowed: address.is_some_and(|ip| network::is_allowed(IpAddr::V4(ip))),
            url: address.map(|ip| format!("http://{ip}:{PORT}/#{}", server.token())),
            trusted: permission::granted(),
            devices: server.devices(),
        }
    }

    fn script(&self) -> String {
        let state = serde_json::json!({
            "online": self.url.is_some(),
            "allowed": self.allowed,
            "qr": self.url.as_deref().filter(|_| self.allowed).map(qr_svg),
            "trusted": self.trusted,
            "devices": self.devices,
        });
        format!("render({state})")
    }
}

fn main() {
    let mut event_loop = EventLoopBuilder::<Wake>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let proxy = event_loop.create_proxy();
    let cursor_proxy = event_loop.create_proxy();
    let server = store::load_token().and_then(|token| {
        let notify = move || {
            let _ = proxy.send_event(Wake::ClientsChanged);
        };
        let screen = Box::new(move |drawing| {
            let _ = cursor_proxy.send_event(Wake::Draw(drawing));
        });
        Server::start(PORT, token, notify, screen)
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
        .with_html(window_page())
        .with_ipc_handler(move |request| match request.body().as_str() {
            "permission" => permission::request(),
            "quit" => {
                let _ = proxy.send_event(Wake::Quit);
            }
            "allow-network" => {
                let _ = proxy.send_event(Wake::AllowNetwork);
            }
            "renew-token" => {
                let _ = proxy.send_event(Wake::RenewToken);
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
    let mut open_window =
        !background || server.is_err() || !permission::granted() || store::networks().is_empty();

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
            Event::UserEvent(Wake::AllowNetwork) => {
                if let Some(signature) = network::local_address().and_then(network::signature) {
                    let _ = store::allow_network(&signature);
                }
                next_check = Instant::now();
            }
            Event::UserEvent(Wake::RenewToken) => {
                if let Ok(server) = &server {
                    let _ = server.renew_token();
                }
                next_check = Instant::now();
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

        let server = match &server {
            Ok(running) => running,
            Err(error) => {
                let state = serde_json::json!({ "error": error.to_string() });
                let _ = webview.evaluate_script(&format!("render({state})"));
                next_check = Instant::now() + Duration::from_secs(3600);
                *control_flow = wait_until(next_check);
                return;
            }
        };
        let state = State::read(server);
        next_check = Instant::now()
            + if state.trusted {
                IDLE_CHECK
            } else {
                SETUP_CHECK
            };
        *control_flow = wait_until(next_check);

        if state.devices.is_empty() == awake.is_some() {
            awake = (!state.devices.is_empty()).then(KeepAwake::new);
            close_at = (!state.devices.is_empty() && state.trusted)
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
