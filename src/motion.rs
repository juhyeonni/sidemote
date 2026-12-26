use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::media;
use crate::mouse::{Mouse, Screen, ScrollStage, ZoomStage};
use crate::server::Command;

const TICK: Duration = Duration::from_micros(8333);
const SMOOTHING_MS: f64 = 10.0;
const MOMENTUM_MS: f64 = 325.0;
/// Glide finishes off steps below a fraction of a pixel, so zoom is scaled up to that size.
const ZOOM_UNITS: f64 = 200.0;
const MIN_FLING: f64 = 0.15;
const MIN_SPEED: f64 = 0.04;

/// Spreads bursts of network input over display frames without losing distance.
#[derive(Default)]
struct Glide {
    x: f64,
    y: f64,
}

impl Glide {
    fn add(&mut self, x: f64, y: f64) {
        self.x += x;
        self.y += y;
    }

    fn is_idle(&self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }

    fn take(&mut self, ms: f64) -> (f64, f64) {
        if self.x.hypot(self.y) < 0.2 {
            return self.drain();
        }
        let share = 1.0 - (-ms / SMOOTHING_MS).exp();
        let step = (self.x * share, self.y * share);
        self.add(-step.0, -step.1);
        step
    }

    fn drain(&mut self) -> (f64, f64) {
        let rest = std::mem::take(self);
        (rest.x, rest.y)
    }
}

/// Velocity in pixels per millisecond, decaying after the fingers lift.
struct Momentum {
    x: f64,
    y: f64,
    started: bool,
}

impl Momentum {
    fn step(&mut self, ms: f64) -> Option<(f64, f64)> {
        if self.x.hypot(self.y) < MIN_SPEED {
            return None;
        }
        let decay = (-ms / MOMENTUM_MS).exp();
        let reach = MOMENTUM_MS * (1.0 - decay);
        let step = (self.x * reach, self.y * reach);
        self.x *= decay;
        self.y *= decay;
        Some(step)
    }
}

pub struct Motion {
    mouse: Mouse,
    cursor: Glide,
    scroll: Glide,
    scrolling: bool,
    zoom: Glide,
    zooming: bool,
    momentum: Option<Momentum>,
}

impl Motion {
    pub fn new(screen: Screen) -> Self {
        Self {
            mouse: Mouse::new(screen),
            cursor: Glide::default(),
            scroll: Glide::default(),
            scrolling: false,
            zoom: Glide::default(),
            zooming: false,
            momentum: None,
        }
    }

    pub fn run(mut self, commands: Receiver<Command>) {
        let mut last = Instant::now();
        loop {
            if self.is_idle() {
                let Ok(command) = commands.recv() else { return };
                self.apply(command);
                last = Instant::now();
                self.tick(TICK);
                continue;
            }
            match commands.recv_timeout(TICK.saturating_sub(last.elapsed())) {
                Ok(command) => self.apply(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if last.elapsed() >= TICK {
                let elapsed = last.elapsed();
                last = Instant::now();
                self.tick(elapsed);
            }
        }
    }

    fn is_idle(&self) -> bool {
        self.cursor.is_idle()
            && self.scroll.is_idle()
            && self.zoom.is_idle()
            && self.momentum.is_none()
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Move { x, y } => return self.cursor.add(limit(x), limit(y)),
            Command::Scroll { x, y } => {
                self.stop_momentum();
                return self.scroll.add(limit(x), limit(y));
            }
            Command::Fling { x, y } => {
                return self.fling(x.clamp(-20.0, 20.0), y.clamp(-20.0, 20.0));
            }
            Command::Zoom { z } => return self.zoom.add(z.clamp(-1.0, 1.0) * ZOOM_UNITS, 0.0),
            Command::ZoomEnd => return self.end_zoom(),
            Command::Stop => return self.stop_momentum(),
            Command::Auth { .. } | Command::Ping | Command::Rest => return,
            _ => {}
        }

        // Buttons must land where the finger already pointed.
        if !self.cursor.is_idle() {
            let (x, y) = self.cursor.drain();
            self.mouse.move_by(x, y);
        }
        match command {
            Command::Click { n } => self.mouse.click(n.clamp(1, 3)),
            Command::Space { k } => self.mouse.control_arrow(&k),
            Command::Right => self.mouse.right_click(),
            Command::Ready { on } => self.mouse.set_drag_ready(on),
            Command::Down => self.mouse.press(),
            Command::Up => self.mouse.release(),
            Command::Text { k } => self.mouse.type_text(&k),
            Command::Connected(label) => self.mouse.show_label(label),
            Command::Media { k } => {
                media::press(&k);
                if let Some(label) = media::label(&k) {
                    self.mouse.show_label(label);
                }
            }
            Command::SmartZoom => self.mouse.smart_zoom(),
            Command::Navigate { k } => self.mouse.navigate(&k),
            Command::Key { k } => self.mouse.tap_key(&k),
            Command::Show { k } => self.mouse.show_label(k.label()),
            Command::Pointer { on } => self.mouse.set_pointer(on),
            Command::Separate { on } => self.mouse.set_separate(on),
            _ => {}
        }
    }

    fn tick(&mut self, elapsed: Duration) {
        let ms = elapsed.as_secs_f64() * 1000.0;
        if !self.cursor.is_idle() {
            let (x, y) = self.cursor.take(ms);
            self.mouse.move_by(x, y);
        }
        if !self.scroll.is_idle() {
            let (x, y) = self.scroll.take(ms);
            self.scroll_by(x, y);
        }
        if !self.zoom.is_idle() {
            let (amount, _) = self.zoom.take(ms);
            self.zoom_by(amount);
        }
        let Some(momentum) = &mut self.momentum else {
            return;
        };
        let Some((x, y)) = momentum.step(ms) else {
            return self.stop_momentum();
        };
        let stage = if momentum.started {
            ScrollStage::MomentumChanged
        } else {
            ScrollStage::MomentumBegan
        };
        momentum.started = true;
        self.mouse.scroll(x, y, stage);
    }

    fn scroll_by(&mut self, x: f64, y: f64) {
        let stage = if self.scrolling {
            ScrollStage::Changed
        } else {
            ScrollStage::Began
        };
        self.scrolling = true;
        self.mouse.scroll(x, y, stage);
    }

    // The amounts are logarithms, so that spreading them over frames multiplies up to the same size.
    fn zoom_by(&mut self, amount: f64) {
        if !self.zooming {
            self.zooming = true;
            self.mouse.zoom(0.0, ZoomStage::Began);
        }
        let factor = (amount / ZOOM_UNITS).exp();
        self.mouse.zoom(factor - 1.0, ZoomStage::Changed);
    }

    fn end_zoom(&mut self) {
        if !self.zoom.is_idle() {
            let (rest, _) = self.zoom.drain();
            self.zoom_by(rest);
        }
        if self.zooming {
            self.zooming = false;
            self.mouse.zoom(0.0, ZoomStage::Ended);
        }
    }

    fn fling(&mut self, x: f64, y: f64) {
        if !self.scroll.is_idle() {
            let (rest_x, rest_y) = self.scroll.drain();
            self.scroll_by(rest_x, rest_y);
        }
        if !self.scrolling {
            return;
        }
        self.scrolling = false;
        self.mouse.scroll(0.0, 0.0, ScrollStage::Ended);
        if x.hypot(y) > MIN_FLING {
            self.momentum = Some(Momentum {
                x,
                y,
                started: false,
            });
        }
    }

    fn stop_momentum(&mut self) {
        if self.momentum.take().is_some_and(|m| m.started) {
            self.mouse.scroll(0.0, 0.0, ScrollStage::MomentumEnded);
        }
    }
}

fn limit(value: f64) -> f64 {
    value.clamp(-5000.0, 5000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glide_keeps_total_distance_and_finishes_quickly() {
        let mut glide = Glide::default();
        glide.add(100.0, -37.5);
        let (mut x, mut y, mut ticks) = (0.0, 0.0, 0);
        while !glide.is_idle() {
            let step = glide.take(8.333);
            x += step.0;
            y += step.1;
            ticks += 1;
        }
        assert!((x - 100.0).abs() < 1e-9 && (y + 37.5).abs() < 1e-9);
        assert!(ticks <= 12, "took {ticks} ticks");
    }

    #[test]
    fn momentum_distance_does_not_depend_on_tick_rate() {
        let distance = |ms: f64| {
            let mut momentum = Momentum {
                x: 0.0,
                y: 2.0,
                started: false,
            };
            std::iter::from_fn(|| momentum.step(ms))
                .map(|s| s.1)
                .sum::<f64>()
        };
        assert!((distance(8.333) - distance(16.667)).abs() < 2.0);
        assert!((distance(8.333) - 2.0 * MOMENTUM_MS).abs() < 20.0);
    }
}
