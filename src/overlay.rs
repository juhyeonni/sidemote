use core_graphics::display::CGDisplay;
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSImage, NSImageView, NSScreenSaverWindowLevel, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSData, NSPoint, NSRect, NSSize};

use crate::mouse::Look;

struct Shape {
    size: NSSize,
    /// The point of the picture that marks the position.
    tip: NSPoint,
    svg: &'static [u8],
}

const ARROW: Shape = Shape {
    size: NSSize::new(39.0, 51.0),
    tip: NSPoint::new(4.5, 4.5),
    svg: br##"<svg xmlns="http://www.w3.org/2000/svg" width="39" height="51" viewBox="0 0 26 34">
<path d="M3 3v22l5.2-4.8 3.6 8.6 4.2-1.8-3.6-8.4h7.2z" fill="#ff7a00" stroke="#fff" stroke-width="2" stroke-linejoin="round"/>
</svg>"##,
};

const LASER: Shape = Shape {
    size: NSSize::new(44.0, 44.0),
    tip: NSPoint::new(22.0, 22.0),
    svg: br##"<svg xmlns="http://www.w3.org/2000/svg" width="44" height="44" viewBox="0 0 44 44">
<circle cx="22" cy="22" r="20" fill="#ff2020" fill-opacity=".25"/>
<circle cx="22" cy="22" r="11" fill="#ff2020" stroke="#fff" stroke-width="2"/>
</svg>"##,
};

impl Shape {
    fn of(look: Look) -> &'static Self {
        match look {
            Look::Arrow => &ARROW,
            Look::Laser => &LASER,
        }
    }
}

/// The second cursor: a click-through window drawn above everything else.
pub struct Overlay {
    window: Retained<NSWindow>,
    view: Retained<NSImageView>,
    look: Option<Look>,
}

impl Overlay {
    pub fn new() -> Self {
        let main = MainThreadMarker::new().expect("overlay needs the main thread");
        let frame = NSRect::new(NSPoint::ZERO, ARROW.size);
        let window = floating_window(main, frame);
        let view = NSImageView::initWithFrame(NSImageView::alloc(main), frame);
        window.setContentView(Some(&view));
        Self {
            window,
            view,
            look: None,
        }
    }

    pub fn show(&mut self, look: Look, x: f64, y: f64) {
        let shape = Shape::of(look);
        if self.look != Some(look) {
            self.look = Some(look);
            self.window.setContentSize(shape.size);
            let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(shape.svg));
            self.view.setImage(image.as_deref());
        }
        let height = CGDisplay::main().bounds().size.height;
        self.window.setFrameOrigin(NSPoint::new(
            x - shape.tip.x,
            height - y - shape.size.height + shape.tip.y,
        ));
        if !self.window.isVisible() {
            self.window.orderFrontRegardless();
        }
    }

    pub fn hide(&self) {
        self.window.orderOut(None);
    }
}

/// A see-through window above everything, on every desktop, that lets clicks pass.
pub fn floating_window(main: MainThreadMarker, frame: NSRect) -> Retained<NSWindow> {
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(main),
            frame,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setIgnoresMouseEvents(true);
    window.setLevel(NSScreenSaverWindowLevel);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    window
}
