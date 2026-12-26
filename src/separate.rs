use std::ffi::c_void;
use std::ptr;

use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::event::CGEvent;
use core_graphics::geometry::{CGPoint, CGRect};
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowListExcludeDesktopElements,
    kCGWindowListOptionOnScreenOnly,
};
use foreign_types::ForeignType;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSWorkspace};
use objc2_foundation::NSPoint;

const WINDOW_UNDER_POINTER: u32 = 91;
const WINDOW_HANDLING_POINTER: u32 = 92;
// Undocumented: the window number and window-local routing that AppKit reads.
const EVENT_WINDOW: u32 = 51;
const EVENT_WINDOW_LOCAL: u32 = 58;
const POPUP_MENU_LAYER: i64 = 101;
const MODAL_LAYER: i64 = 8;
const DOCK_LAYER: i64 = 20;
const MENU_BAR_LAYERS: std::ops::RangeInclusive<i64> = 24..=25;
const MENU_BAR_MAX_HEIGHT: f64 = 60.0;
const AX_TIMEOUT_SECONDS: f32 = 0.5;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGEventSetWindowLocation(event: *mut c_void, point: CGPoint);
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(element: CFTypeRef, seconds: f32) -> i32;
    fn AXUIElementCopyElementAtPosition(
        app: CFTypeRef,
        x: f32,
        y: f32,
        element: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementCopyActionNames(element: CFTypeRef, names: *mut CFArrayRef) -> i32;
    fn AXUIElementPerformAction(element: CFTypeRef, action: CFStringRef) -> i32;
}

/// The window below the drawn cursor. Events go straight to its process, so the
/// system cursor stays where it is.
#[derive(Clone, Copy)]
pub struct Target {
    pid: i32,
    window: i64,
    origin: CGPoint,
    height: f64,
    layer: i64,
}

#[derive(Debug, PartialEq)]
enum Surface {
    App,
    MenuBar,
    Ignored,
}

impl Surface {
    // Window managers keep invisible full-screen windows in the menu bar layers.
    fn of(layer: i64, height: f64) -> Self {
        if (0..=MODAL_LAYER).contains(&layer) || layer == POPUP_MENU_LAYER {
            Self::App
        } else if MENU_BAR_LAYERS.contains(&layer) && height <= MENU_BAR_MAX_HEIGHT {
            Self::MenuBar
        } else {
            Self::Ignored
        }
    }
}

impl Target {
    /// None over the menu bar and the desktop, which only react to the system cursor.
    pub fn at(point: CGPoint) -> Option<Self> {
        windows_at(point)
            .into_iter()
            .find_map(|target| match Surface::of(target.layer, target.height) {
                Surface::App => Some(Some(target)),
                Surface::MenuBar => Some(None),
                Surface::Ignored => None,
            })
            .flatten()
    }

    /// The Dock window can span the whole screen, so it only counts where it has an item.
    pub fn dock_at(point: CGPoint) -> Option<Self> {
        windows_at(point)
            .into_iter()
            .find(|target| target.layer == DOCK_LAYER)
    }

    pub fn is_menu(self) -> bool {
        self.layer == POPUP_MENU_LAYER
    }

    pub fn same_app(self, other: Self) -> bool {
        self.pid == other.pid
    }

    pub fn is_frontmost(self) -> bool {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .is_some_and(|app| app.processIdentifier() == self.pid)
    }

    /// Tells only this app that it became active or inactive. The real front app is unchanged.
    pub fn pretend_active(self, active: bool) {
        let subtype = if active { 1 } else { 2 };
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::AppKitDefined,
            NSPoint::ZERO,
            NSEventModifierFlags::empty(),
            0.0,
            self.window as isize,
            None,
            subtype,
            0,
            0,
        );
        let Some(event) = event.and_then(|e| e.CGEvent()) else {
            return;
        };
        objc2_core_graphics::CGEvent::post_to_pid(self.pid, Some(&event));
    }

    pub fn post_key(self, event: &CGEvent) {
        event.post_to_pid(self.pid);
    }

    pub fn post(self, event: &CGEvent) {
        event.set_integer_value_field(WINDOW_UNDER_POINTER, self.window);
        event.set_integer_value_field(WINDOW_HANDLING_POINTER, self.window);
        event.set_integer_value_field(EVENT_WINDOW, self.window);
        event.set_integer_value_field(EVENT_WINDOW_LOCAL, 1);
        let at = event.location();
        let local = CGPoint::new(at.x - self.origin.x, at.y - self.origin.y);
        unsafe { CGEventSetWindowLocation(event.as_ptr().cast(), local) };
        event.post_to_pid(self.pid);
    }

    pub fn perform(self, action: &'static str, point: CGPoint) -> bool {
        unsafe {
            let app = CFType::wrap_under_create_rule(AXUIElementCreateApplication(self.pid));
            AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), AX_TIMEOUT_SECONDS);
            let mut found: CFTypeRef = ptr::null();
            let (x, y) = (point.x as f32, point.y as f32);
            if AXUIElementCopyElementAtPosition(app.as_CFTypeRef(), x, y, &mut found) != 0
                || found.is_null()
            {
                return false;
            }
            let element = CFType::wrap_under_create_rule(found);
            let mut names: CFArrayRef = ptr::null();
            if AXUIElementCopyActionNames(element.as_CFTypeRef(), &mut names) != 0
                || names.is_null()
            {
                return false;
            }
            let names = CFArray::<*const c_void>::wrap_under_create_rule(names);
            let wanted = CFString::from_static_string(action);
            let supported = names
                .iter()
                .any(|name| CFString::wrap_under_get_rule(*name as CFStringRef) == wanted);
            supported
                && AXUIElementPerformAction(element.as_CFTypeRef(), wanted.as_concrete_TypeRef())
                    == 0
        }
    }
}

fn windows_at(point: CGPoint) -> Vec<Target> {
    let options = kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements;
    let Some(windows) = copy_window_info(options, kCGNullWindowID) else {
        return Vec::new();
    };
    let own_pid = std::process::id() as i64;
    let read = |window: *const c_void| {
        let info: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(window as CFDictionaryRef) };
        let number = |key| {
            info.find(CFString::from_static_string(key))?
                .downcast::<CFNumber>()
        };
        let pid = number("kCGWindowOwnerPID")?.to_i64()?;
        if pid == own_pid || number("kCGWindowAlpha")?.to_f64()? == 0.0 {
            return None;
        }
        let bounds = info
            .find(CFString::from_static_string("kCGWindowBounds"))?
            .downcast::<CFDictionary>()?;
        let frame = CGRect::from_dict_representation(&bounds)?;
        let target = Target {
            pid: pid as i32,
            window: number("kCGWindowNumber")?.to_i64()?,
            origin: frame.origin,
            height: frame.size.height,
            layer: number("kCGWindowLayer")?.to_i64()?,
        };
        frame.contains(&point).then_some(target)
    };
    windows.iter().filter_map(|window| read(*window)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_screen_overlays_do_not_count_as_the_menu_bar() {
        assert_eq!(Surface::of(24, 29.0), Surface::MenuBar);
        assert_eq!(Surface::of(25, 878.0), Surface::Ignored);
        assert_eq!(Surface::of(23, 878.0), Surface::Ignored);
        assert_eq!(Surface::of(0, 878.0), Surface::App);
        assert_eq!(Surface::of(POPUP_MENU_LAYER, 300.0), Surface::App);
    }
}
