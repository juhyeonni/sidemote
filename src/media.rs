use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_graphics::{CGEvent, CGEventTapLocation};
use objc2_foundation::NSPoint;

// From IOKit/hidsystem: the subtype of media key events and the NX_KEYTYPE codes.
const MEDIA_KEYS: i16 = 8;
const KEY_DOWN: isize = 0xa;
const KEY_UP: isize = 0xb;

/// Media keys work whichever app is in front, like the ones on a keyboard.
pub fn press(name: &str) {
    let key: isize = match name {
        "volume-up" => 0,
        "volume-down" => 1,
        "mute" => 7,
        "play" => 16,
        "next" => 17,
        "previous" => 18,
        _ => return,
    };
    for state in [KEY_DOWN, KEY_UP] {
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::SystemDefined,
            NSPoint::ZERO,
            NSEventModifierFlags((state as usize) << 8),
            0.0,
            0,
            None,
            MEDIA_KEYS,
            (key << 16) | (state << 8),
            -1,
        );
        if let Some(event) = event.and_then(|e| e.CGEvent()) {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
    }
}
