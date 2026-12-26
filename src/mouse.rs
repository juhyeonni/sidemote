use std::thread::sleep;
use std::time::{Duration, Instant};

use core_graphics::display::CGDisplay;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, EventField, KeyCode,
    ScrollEventUnit,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGPoint;

use foreign_types::ForeignType;
use serde::Deserialize;

use crate::hud::Label;
use crate::lang::Words;
use crate::separate::Target;

const HID: CGEventTapLocation = CGEventTapLocation::HID;

#[derive(Clone, Copy, PartialEq)]
pub enum ScrollStage {
    Began,
    Changed,
    Ended,
    MomentumBegan,
    MomentumChanged,
    MomentumEnded,
}

impl ScrollStage {
    // Values of kCGScrollWheelEventScrollPhase and kCGScrollWheelEventMomentumPhase.
    fn phases(self) -> (i64, i64) {
        match self {
            Self::Began => (1, 0),
            Self::Changed => (2, 0),
            Self::Ended => (4, 0),
            Self::MomentumBegan => (0, 1),
            Self::MomentumChanged => (0, 2),
            Self::MomentumEnded => (0, 3),
        }
    }
}

const ACTIVATION_DELAY: Duration = Duration::from_millis(30);
// Hangul input methods pass the space key through, so they leave the attached text alone.
// macOS drops made-up codes above 126.
const TEXT_KEY: u16 = KeyCode::SPACE;
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGEventSetType(event: *mut std::ffi::c_void, kind: u32);
}

// Undocumented: how the window server describes trackpad gestures.
const GESTURE_EVENT: u32 = 29;
const GESTURE_KIND: u32 = 110;
const GESTURE_PHASE: u32 = 132;
const ZOOM_AMOUNT: u32 = 113;
const ZOOM_GESTURE: i64 = 8;
const SMART_ZOOM_GESTURE: i64 = 22;
/// An app that was just woken drops gestures for a moment longer than clicks.
const GESTURE_DELAY: Duration = Duration::from_millis(120);
const OFF_SCREEN: CGPoint = CGPoint { x: -1.0, y: -1.0 };
const SCROLL_PAUSE: Duration = Duration::from_millis(150);
const MARK_INTERVAL: Duration = Duration::from_millis(15);
const SCROLL_PHASE: u32 = 99;
const MOMENTUM_PHASE: u32 = 123;

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Arrow,
    Laser,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Cursor,
    Keyboard,
    Present,
    Media,
}

impl Mode {
    pub fn label(self) -> Label {
        match self {
            Self::Cursor => Label("cursorarrow", Words("Cursor", "커서", "カーソル")),
            Self::Keyboard => Label("keyboard", Words("Keyboard", "키보드", "キーボード")),
            Self::Present => Label("play.rectangle", Words("Slides", "발표", "スライド")),
            Self::Media => Label("music.note", Words("Media", "미디어", "メディア")),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum ZoomStage {
    Began = 1,
    Changed = 2,
    Ended = 4,
}

/// What just happened at the cursor.
#[derive(Clone, Copy, PartialEq)]
pub enum Effect {
    Click,
    RightClick,
    /// A drag is ready or under way.
    Hold,
    Drop,
    /// A drag was ready but never started.
    Cancel,
}

/// What the window side draws on top of the screen.
pub enum Drawing {
    Cursor(Option<(Look, f64, f64)>),
    Label(Label, f64, f64),
    /// Pixels per millisecond to the right and down.
    Scroll((f64, f64), f64, f64),
    Effect(Effect, f64, f64),
}

pub type Screen = Box<dyn Fn(Drawing) + Send>;

pub struct Mouse {
    separate: Option<CGPoint>,
    pointer: Option<CGPoint>,
    last_pointer: Option<CGPoint>,
    target: Option<Target>,
    activated: Option<Target>,
    screen: Screen,
    scroll_rest: (f64, f64),
    scroll_speed: (f64, f64),
    last_scroll: Option<Instant>,
    last_mark: Option<Instant>,
    last_move: Option<(Instant, CGPoint)>,
    is_down: bool,
}

impl Mouse {
    pub fn new(screen: Screen) -> Self {
        Self {
            separate: None,
            pointer: None,
            last_pointer: None,
            target: None,
            activated: None,
            screen,
            scroll_rest: (0.0, 0.0),
            scroll_speed: (0.0, 0.0),
            last_scroll: None,
            last_mark: None,
            last_move: None,
            is_down: false,
        }
    }

    pub fn set_separate(&mut self, on: bool) {
        if on == self.separate.is_some() {
            return;
        }
        self.release();
        self.deactivate();
        self.separate = if on { self.position() } else { None };
        self.show();
    }

    /// A dot for pointing at slides. It never touches the system cursor.
    pub fn set_pointer(&mut self, on: bool) {
        if on == self.pointer.is_some() {
            return;
        }
        self.last_pointer = self.pointer.or(self.last_pointer);
        self.pointer = if on {
            self.last_pointer.or_else(|| self.display_center())
        } else {
            None
        };
        self.show();
    }

    fn display_center(&self) -> Option<CGPoint> {
        let bounds = display_at(self.position()?)
            .unwrap_or_else(CGDisplay::main)
            .bounds();
        Some(CGPoint::new(
            bounds.origin.x + bounds.size.width / 2.0,
            bounds.origin.y + bounds.size.height / 2.0,
        ))
    }

    fn show(&self) {
        let laser = self.pointer.map(|p| (Look::Laser, p.x, p.y));
        let arrow = self.separate.map(|p| (Look::Arrow, p.x, p.y));
        (self.screen)(Drawing::Cursor(laser.or(arrow)));
    }

    /// The phone tells when moving the finger would start a drag.
    pub fn set_drag_ready(&mut self, on: bool) {
        if !self.is_down {
            self.show_effect(if on { Effect::Hold } else { Effect::Cancel });
        }
    }

    fn show_effect(&self, effect: Effect) {
        if let Some(at) = self.position() {
            (self.screen)(Drawing::Effect(effect, at.x, at.y));
        }
    }

    /// Says something beside the cursor, where the eyes already are.
    pub fn show_label(&self, label: Label) {
        if let Some(at) = self.position() {
            (self.screen)(Drawing::Label(label, at.x, at.y));
        }
    }

    fn send(&self, event: &CGEvent) {
        event.set_flags(event.get_flags() - CGEventFlags::CGEventFlagControl);
        if self.separate.is_none() {
            event.post(HID);
        } else if let Some(target) = self.target {
            target.post(event);
        }
    }

    pub fn move_by(&mut self, dx: f64, dy: f64) {
        if let Some(from) = self.pointer {
            self.pointer = Some(clamp(CGPoint::new(from.x + dx, from.y + dy), from));
            return self.show();
        }
        let Some(from) = self.position() else { return };
        let to = clamp(CGPoint::new(from.x + dx, from.y + dy), from);
        if self.separate.is_some() {
            self.separate = Some(to);
            self.show();
            if !self.is_down {
                return;
            }
        }
        if self.is_down {
            (self.screen)(Drawing::Effect(Effect::Hold, to.x, to.y));
        }
        self.last_move = Some((Instant::now(), to));
        let kind = if self.is_down {
            CGEventType::LeftMouseDragged
        } else {
            CGEventType::MouseMoved
        };
        let Some(event) = mouse_event(kind, to, CGMouseButton::Left) else {
            return;
        };
        event.set_double_value_field(EventField::MOUSE_EVENT_DELTA_X, dx);
        event.set_double_value_field(EventField::MOUSE_EVENT_DELTA_Y, dy);
        self.send(&event);
    }

    pub fn click(&mut self, count: i64) {
        self.show_effect(Effect::Click);
        self.aim();
        if self.press_dock_item() {
            return;
        }
        let events = [CGEventType::LeftMouseDown, CGEventType::LeftMouseUp];
        if self.click_with_system_cursor(events, CGMouseButton::Left) {
            return;
        }
        self.activate();
        self.button(CGEventType::LeftMouseDown, CGMouseButton::Left, count);
        self.button(CGEventType::LeftMouseUp, CGMouseButton::Left, count);
    }

    pub fn right_click(&mut self) {
        self.show_effect(Effect::RightClick);
        self.aim();
        if self.show_menu() {
            return;
        }
        let events = [CGEventType::RightMouseDown, CGEventType::RightMouseUp];
        if self.click_with_system_cursor(events, CGMouseButton::Right) {
            return;
        }
        self.activate();
        self.button(CGEventType::RightMouseDown, CGMouseButton::Right, 1);
        self.button(CGEventType::RightMouseUp, CGMouseButton::Right, 1);
    }

    pub fn press(&mut self) {
        if !self.is_down {
            self.is_down = true;
            self.show_effect(Effect::Hold);
            self.aim();
            self.activate();
            self.button(CGEventType::LeftMouseDown, CGMouseButton::Left, 1);
        }
    }

    pub fn release(&mut self) {
        if self.is_down {
            self.is_down = false;
            self.show_effect(Effect::Drop);
            self.button(CGEventType::LeftMouseUp, CGMouseButton::Left, 1);
        }
    }

    pub fn scroll(&mut self, dx: f64, dy: f64, stage: ScrollStage) {
        if stage == ScrollStage::Began {
            self.scroll_rest = (0.0, 0.0);
            self.aim();
        }
        self.show_scroll(dx, dy);
        // Scroll events carry whole pixels, so carry the fraction over to the next one.
        let (x, y) = (self.scroll_rest.0 + dx, self.scroll_rest.1 + dy);
        self.scroll_rest = (x.fract(), y.fract());
        let (x, y) = (x as i32, y as i32);
        if x == 0 && y == 0 && matches!(stage, ScrollStage::Changed | ScrollStage::MomentumChanged)
        {
            return;
        }
        let Some(source) = source() else { return };
        let Ok(event) = CGEvent::new_scroll_event(source, ScrollEventUnit::PIXEL, 2, y, x, 0)
        else {
            return;
        };
        let (scroll, momentum) = stage.phases();
        event.set_integer_value_field(SCROLL_PHASE, scroll);
        event.set_integer_value_field(MOMENTUM_PHASE, momentum);
        if let Some(point) = self.separate {
            event.set_location(point);
        }
        self.send(&event);
    }

    pub fn control_arrow(&self, direction: &str) {
        let code = match direction {
            "left" => KeyCode::LEFT_ARROW,
            "right" => KeyCode::RIGHT_ARROW,
            "up" => KeyCode::UP_ARROW,
            "down" => KeyCode::DOWN_ARROW,
            _ => return,
        };
        // Mission Control and App Exposé announce themselves.
        match direction {
            "left" => self.show_label(Label(
                "arrow.left",
                Words("Desktop on the left", "왼쪽 데스크탑", "左のデスクトップ"),
            )),
            "right" => self.show_label(Label(
                "arrow.right",
                Words(
                    "Desktop on the right",
                    "오른쪽 데스크탑",
                    "右のデスクトップ",
                ),
            )),
            _ => {}
        }
        let control = CGEventFlags::CGEventFlagControl;
        let arrow = control | CGEventFlags::CGEventFlagSecondaryFn;
        // Control needs its own release, or macOS keeps it held and turns clicks into right clicks.
        press_key(KeyCode::CONTROL, true, control);
        press_key(code, true, arrow);
        press_key(code, false, arrow);
        press_key(KeyCode::CONTROL, false, CGEventFlags::empty());
    }

    /// Magnifies by a fraction of the current size, like a pinch on a trackpad.
    pub fn zoom(&mut self, amount: f64, stage: ZoomStage) {
        if stage == ZoomStage::Began {
            self.aim_gesture();
        }
        self.gesture(ZOOM_GESTURE, |event| {
            event.set_integer_value_field(GESTURE_PHASE, stage as i64);
            event.set_double_value_field(ZOOM_AMOUNT, amount);
        });
    }

    /// Fits what is under the cursor to the window, or goes back.
    pub fn smart_zoom(&mut self) {
        self.aim_gesture();
        self.gesture(SMART_ZOOM_GESTURE, |_| {});
    }

    fn aim_gesture(&mut self) {
        self.aim();
        if self.activate() {
            sleep(GESTURE_DELAY);
        }
    }

    fn gesture(&self, kind: i64, describe: impl Fn(&CGEvent)) {
        let Some(event) = source().and_then(|s| CGEvent::new(s).ok()) else {
            return;
        };
        unsafe { CGEventSetType(event.as_ptr().cast(), GESTURE_EVENT) };
        event.set_integer_value_field(GESTURE_KIND, kind);
        describe(&event);
        if let Some(point) = self.separate {
            event.set_location(point);
        }
        self.send(&event);
    }

    fn show_scroll(&mut self, dx: f64, dy: f64) {
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let now = Instant::now();
        let gap = self.last_scroll.replace(now).map(|at| now - at);
        let Some(gap) = gap.filter(|gap| *gap < SCROLL_PAUSE) else {
            self.scroll_speed = (0.0, 0.0);
            return;
        };
        let ms = (gap.as_secs_f64() * 1000.0).max(4.0);
        self.scroll_speed.0 += (dx / ms - self.scroll_speed.0) * 0.3;
        self.scroll_speed.1 += (dy / ms - self.scroll_speed.1) * 0.3;
        if self.last_mark.is_some_and(|at| now - at < MARK_INTERVAL) {
            return;
        }
        self.last_mark = Some(now);
        if let Some(at) = self.position() {
            (self.screen)(Drawing::Scroll(self.scroll_speed, at.x, at.y));
        }
    }

    /// Command-[ and Command-], which browsers and Finder use for back and forward.
    pub fn navigate(&mut self, direction: &str) {
        let (code, label) = match direction {
            "back" => (
                KeyCode::ANSI_LEFT_BRACKET,
                Label("chevron.left", Words("Back", "뒤로", "戻る")),
            ),
            "forward" => (
                KeyCode::ANSI_RIGHT_BRACKET,
                Label("chevron.right", Words("Forward", "앞으로", "進む")),
            ),
            _ => return,
        };
        self.show_label(label);
        self.aim();
        self.activate();
        let command = CGEventFlags::CGEventFlagCommand;
        let system_wide = self.separate.is_none();
        if system_wide {
            press_key(KeyCode::COMMAND, true, command);
        }
        for down in [true, false] {
            if let Some(event) = key_event(code, down, command) {
                self.send_key(&event);
            }
        }
        if system_wide {
            press_key(KeyCode::COMMAND, false, CGEventFlags::empty());
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.activate();
        for down in [true, false] {
            if let Some(event) = key_event(TEXT_KEY, down, CGEventFlags::empty()) {
                event.set_string(text);
                self.send_key(&event);
            }
        }
    }

    pub fn tap_key(&mut self, name: &str) {
        self.activate();
        let arrow = CGEventFlags::CGEventFlagSecondaryFn | CGEventFlags::CGEventFlagNumericPad;
        let (code, flags) = match name {
            "enter" => (KeyCode::RETURN, CGEventFlags::empty()),
            "backspace" => (KeyCode::DELETE, CGEventFlags::empty()),
            "tab" => (KeyCode::TAB, CGEventFlags::empty()),
            "esc" => (KeyCode::ESCAPE, CGEventFlags::empty()),
            // Blanks the screen in Keynote, PowerPoint and Google Slides, in any keyboard language.
            "period" => (KeyCode::ANSI_PERIOD, CGEventFlags::empty()),
            "left" => (KeyCode::LEFT_ARROW, arrow),
            "right" => (KeyCode::RIGHT_ARROW, arrow),
            "up" => (KeyCode::UP_ARROW, arrow),
            "down" => (KeyCode::DOWN_ARROW, arrow),
            _ => return,
        };
        for down in [true, false] {
            if let Some(event) = key_event(code, down, flags) {
                self.send_key(&event);
            }
        }
    }

    fn send_key(&self, event: &CGEvent) {
        match self.separate.and(self.target) {
            Some(target) => target.post_key(event),
            None => event.post(HID),
        }
    }

    fn aim(&mut self) {
        self.target = self.separate.and_then(Target::at);
    }

    /// The Dock ignores events sent to its process.
    fn press_dock_item(&self) -> bool {
        self.separate.is_some_and(|point| {
            Target::dock_at(point).is_some_and(|dock| dock.perform("AXPress", point))
        })
    }

    fn show_menu(&self) -> bool {
        let Some(point) = self.separate else {
            return false;
        };
        Target::dock_at(point).is_some_and(|dock| dock.perform("AXShowMenu", point))
            || self.target.is_some_and(|t| t.perform("AXShowMenu", point))
    }

    /// Open menus, the menu bar and the desktop only react to the system cursor.
    /// Borrows it for one click, then puts it back.
    fn click_with_system_cursor(&self, events: [CGEventType; 2], button: CGMouseButton) -> bool {
        let Some(point) = self.separate else {
            return false;
        };
        if self.target.is_some_and(|t| !t.is_menu()) {
            return false;
        }
        let Some(home) = source().and_then(|s| CGEvent::new(s).ok()) else {
            return false;
        };
        // A menu item has to light up under the cursor before it accepts a click.
        for kind in [CGEventType::MouseMoved, events[0], events[1]] {
            if let Some(event) = mouse_event(kind, point, button) {
                event.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, 1);
                event.post(HID);
            }
            sleep(ACTIVATION_DELAY);
        }
        if let Some(event) = mouse_event(CGEventType::MouseMoved, home.location(), button) {
            event.post(HID);
        }
        true
    }

    // Inactive windows swallow the first click, so their app has to believe it is active.
    // True if it was not and had to be told.
    fn activate(&mut self) -> bool {
        let Some(target) = self.target else {
            return false;
        };
        if self.activated.is_some_and(|a| a.same_app(target)) {
            return false;
        }
        self.deactivate();
        if target.is_frontmost() {
            return false;
        }
        target.pretend_active(true);
        self.activated = Some(target);
        sleep(ACTIVATION_DELAY);
        // The first click only makes the window key, so spend one off screen.
        for kind in [CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
            if let Some(event) = mouse_event(kind, OFF_SCREEN, CGMouseButton::Left) {
                target.post(&event);
            }
        }
        sleep(ACTIVATION_DELAY);
        true
    }

    fn deactivate(&mut self) {
        if let Some(target) = self.activated.take()
            && !target.is_frontmost()
        {
            target.pretend_active(false);
        }
    }

    fn button(&self, kind: CGEventType, button: CGMouseButton, count: i64) {
        let Some(event) = self.position().and_then(|p| mouse_event(kind, p, button)) else {
            return;
        };
        event.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, count);
        self.send(&event);
    }

    // The window server lags behind posted events, so trust our own position mid-gesture.
    fn position(&self) -> Option<CGPoint> {
        if self.separate.is_some() {
            return self.separate;
        }
        if let Some((at, point)) = self.last_move
            && at.elapsed() < Duration::from_millis(100)
        {
            return Some(point);
        }
        Some(CGEvent::new(source()?).ok()?.location())
    }
}

fn key_event(code: u16, down: bool, flags: CGEventFlags) -> Option<CGEvent> {
    let event = CGEvent::new_keyboard_event(source()?, code, down).ok()?;
    event.set_flags(flags);
    Some(event)
}

fn press_key(code: u16, down: bool, flags: CGEventFlags) {
    if let Some(event) = key_event(code, down, flags) {
        event.post(HID);
    }
}

fn source() -> Option<CGEventSource> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok()
}

fn mouse_event(kind: CGEventType, point: CGPoint, button: CGMouseButton) -> Option<CGEvent> {
    CGEvent::new_mouse_event(source()?, kind, point, button).ok()
}

pub fn display_at(point: CGPoint) -> Option<CGDisplay> {
    let (ids, _) = CGDisplay::displays_with_point(point, 1).ok()?;
    ids.first().map(|id| CGDisplay::new(*id))
}

fn clamp(to: CGPoint, from: CGPoint) -> CGPoint {
    if display_at(to).is_some() {
        return to;
    }
    let bounds = display_at(from).unwrap_or_else(CGDisplay::main).bounds();
    let (origin, size) = (bounds.origin, bounds.size);
    CGPoint::new(
        to.x.max(origin.x).min(origin.x + size.width - 1.0),
        to.y.max(origin.y).min(origin.y + size.height - 1.0),
    )
}
