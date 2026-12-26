use core_graphics::display::CGDisplay;
use core_graphics::geometry::CGPoint;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBox, NSBoxType, NSColor, NSFont, NSImage, NSImageView, NSTextField, NSTitlePosition, NSWindow,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::mouse::{Mode, display_at};
use crate::overlay::floating_window;

const HEIGHT: f64 = 44.0;
const PADDING: f64 = 14.0;
const ICON: f64 = 22.0;
const GAP: f64 = 8.0;
/// Clear of the second cursor, which is the largest thing at the position.
const OFFSET: f64 = 44.0;

/// Shows the mode the phone just switched to, so nobody has to look at the phone.
pub struct Hud {
    window: Retained<NSWindow>,
    icon: Retained<NSImageView>,
    label: Retained<NSTextField>,
}

fn describe(mode: Mode) -> (&'static str, &'static str) {
    match mode {
        Mode::Cursor => ("cursorarrow", "커서"),
        Mode::Keyboard => ("keyboard", "키보드"),
        Mode::Present => ("play.rectangle", "프레젠테이션"),
        Mode::Media => ("music.note", "미디어"),
    }
}

impl Hud {
    pub fn new() -> Self {
        let main = MainThreadMarker::new().expect("the HUD needs the main thread");
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(200.0, HEIGHT));
        let window = floating_window(main, frame);

        let panel = NSBox::initWithFrame(NSBox::alloc(main), frame);
        panel.setBoxType(NSBoxType::Custom);
        panel.setTitlePosition(NSTitlePosition::NoTitle);
        panel.setBorderWidth(0.0);
        panel.setCornerRadius(HEIGHT / 2.0);
        panel.setContentViewMargins(NSSize::ZERO);
        panel.setFillColor(&NSColor::colorWithWhite_alpha(0.0, 0.85));

        let icon = NSImageView::initWithFrame(
            NSImageView::alloc(main),
            NSRect::new(
                NSPoint::new(PADDING, (HEIGHT - ICON) / 2.0),
                NSSize::new(ICON, ICON),
            ),
        );
        icon.setContentTintColor(Some(&NSColor::whiteColor()));
        let label = NSTextField::labelWithString(&NSString::new(), main);
        label.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
        label.setTextColor(Some(&NSColor::whiteColor()));

        panel.addSubview(&icon);
        panel.addSubview(&label);
        window.setContentView(Some(&panel));
        Self {
            window,
            icon,
            label,
        }
    }

    pub fn show(&self, mode: Mode, x: f64, y: f64) {
        let (symbol, name) = describe(mode);
        let name = NSString::from_str(name);
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(symbol),
            Some(&name),
        );
        self.icon.setImage(image.as_deref());
        self.label.setStringValue(&name);
        self.label.sizeToFit();
        let text = self.label.frame().size;
        let text_x = PADDING + ICON + GAP;
        self.label
            .setFrameOrigin(NSPoint::new(text_x, (HEIGHT - text.height) / 2.0));

        let width = text_x + text.width + PADDING;
        let screen = display_at(CGPoint::new(x, y))
            .unwrap_or_else(CGDisplay::main)
            .bounds();
        let left = beside(x, width, screen.origin.x, screen.size.width);
        let top = beside(y, HEIGHT, screen.origin.y, screen.size.height);
        let bottom = CGDisplay::main().bounds().size.height - top - HEIGHT;
        self.window.setFrame_display(
            NSRect::new(NSPoint::new(left, bottom), NSSize::new(width, HEIGHT)),
            true,
        );
        self.window.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.window.orderOut(None);
    }
}

/// After the cursor, or before it when the screen ends there.
fn beside(at: f64, length: f64, start: f64, size: f64) -> f64 {
    let after = at + OFFSET;
    if after + length <= start + size {
        after
    } else {
        (at - OFFSET / 2.0 - length).max(start)
    }
}

#[cfg(test)]
mod tests {
    use super::beside;

    #[test]
    fn stays_on_the_screen() {
        assert_eq!(beside(100.0, 150.0, 0.0, 1000.0), 144.0);
        assert_eq!(beside(990.0, 150.0, 0.0, 1000.0), 818.0);
        assert_eq!(beside(1400.0, 150.0, 1352.0, 200.0), 1352.0);
    }
}
