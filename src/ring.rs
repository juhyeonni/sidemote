use core_graphics::display::CGDisplay;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSView, NSWindow, NSWorkspace};
use objc2_core_graphics::CGPath;
use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::{
    CABasicAnimation, CALayer, CAMediaTiming, CAShapeLayer, CATransaction, CATransform3D,
};

use crate::mouse::Effect;
use crate::overlay::floating_window;

const SIZE: f64 = 84.0;
const RADIUS: f64 = 36.0;
const SMALL: f64 = 0.25;
const HELD: f64 = 0.55;
pub const SECONDS: f64 = 0.28;

/// A ring at the cursor: it spreads for a click, closes in for a right click and stays for a drag.
pub struct Ring {
    window: Retained<NSWindow>,
    layer: Retained<CALayer>,
}

impl Ring {
    pub fn new() -> Self {
        let main = MainThreadMarker::new().expect("the ring needs the main thread");
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(SIZE, SIZE));
        let window = floating_window(main, frame);

        let layer = CALayer::new();
        layer.setFrame(frame);
        layer.setOpacity(0.0);
        // Dark below white, so the ring shows on any background.
        for (color, width) in [
            (NSColor::colorWithWhite_alpha(0.0, 0.55), 7.0),
            (NSColor::whiteColor(), 3.5),
        ] {
            layer.addSublayer(&circle(frame, &color, width, window.backingScaleFactor()));
        }

        let root = CALayer::new();
        root.addSublayer(&layer);
        let view = NSView::new(main);
        view.setLayer(Some(&root));
        view.setWantsLayer(true);
        window.setContentView(Some(&view));
        Self { window, layer }
    }

    /// True when the ring disappears by itself and the window can be hidden after `SECONDS`.
    pub fn show(&self, effect: Effect, x: f64, y: f64) -> bool {
        let height = CGDisplay::main().bounds().size.height;
        let half = SIZE / 2.0;
        self.window
            .setFrameOrigin(NSPoint::new(x - half, height - y - half));
        if !self.window.isVisible() {
            self.window.orderFrontRegardless();
        }
        match effect {
            Effect::Click => self.play(SMALL, 1.0),
            Effect::RightClick => self.play(1.0, SMALL),
            Effect::Hold => self.rest(HELD, 1.0),
            Effect::Drop => self.play(HELD, 1.0),
            Effect::Cancel => self.play(HELD, HELD),
        }
        effect != Effect::Hold
    }

    pub fn hide(&self) {
        self.window.orderOut(None);
    }

    fn rest(&self, scale: f64, opacity: f32) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.layer.removeAllAnimations();
        self.layer
            .setTransform(CATransform3D::new_scale(scale, scale, 1.0));
        self.layer.setOpacity(opacity);
        CATransaction::commit();
    }

    fn play(&self, from: f64, to: f64) {
        self.rest(to, 0.0);
        let still = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        let from = if still { to } else { from };
        self.animate("transform.scale", from, to);
        self.animate("opacity", 1.0, 0.0);
    }

    fn animate(&self, key: &str, from: f64, to: f64) {
        let key = NSString::from_str(key);
        let animation = CABasicAnimation::animationWithKeyPath(Some(&key));
        unsafe {
            animation.setFromValue(Some(&NSNumber::new_f64(from)));
            animation.setToValue(Some(&NSNumber::new_f64(to)));
        }
        animation.setDuration(SECONDS);
        self.layer.addAnimation_forKey(&animation, Some(&key));
    }
}

fn circle(frame: NSRect, color: &NSColor, width: f64, scale: f64) -> Retained<CAShapeLayer> {
    let inset = SIZE / 2.0 - RADIUS;
    let bounds = NSRect::new(
        NSPoint::new(inset, inset),
        NSSize::new(RADIUS * 2.0, RADIUS * 2.0),
    );
    let circle = CAShapeLayer::new();
    circle.setFrame(frame);
    circle.setContentsScale(scale);
    let path = unsafe { CGPath::with_ellipse_in_rect(bounds, std::ptr::null()) };
    circle.setPath(Some(&path));
    circle.setFillColor(None);
    circle.setStrokeColor(Some(&color.CGColor()));
    circle.setLineWidth(width);
    circle
}
