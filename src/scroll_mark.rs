use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSWindow;
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::{CALayer, CAShapeLayer, CATransaction};

use crate::overlay::{centre_on, layer_window, outline};

const SIZE: f64 = 100.0;
const SHORTEST: f64 = 16.0;
const LONGEST: f64 = 72.0;
const HEAD: f64 = 8.0;
/// Keeps the arrow off the tip of the cursor, on the side its body does not cover.
const OFFSET: f64 = 34.0;

/// An arrow beside the cursor that points where the page moves and grows with the speed.
pub struct ScrollMark {
    window: Retained<NSWindow>,
    layer: Retained<CALayer>,
    strokes: [Retained<CAShapeLayer>; 2],
}

impl ScrollMark {
    pub fn new() -> Self {
        let main = MainThreadMarker::new().expect("the scroll mark needs the main thread");
        let (window, layer) = layer_window(main, SIZE);
        let strokes = outline(&window, &layer);
        Self {
            window,
            layer,
            strokes,
        }
    }

    /// The speed is in pixels per millisecond.
    pub fn show(&self, (vx, vy): (f64, f64), x: f64, y: f64) {
        let speed = vx.hypot(vy);
        let vertical = vy.abs() >= vx.abs();
        let path = arrow(vertical, if vertical { vy } else { vx }, length(speed));
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for stroke in &self.strokes {
            stroke.setPath(Some(&path));
        }
        self.layer.setOpacity((speed * 4.0).clamp(0.25, 1.0) as f32);
        CATransaction::commit();
        if vertical {
            centre_on(&self.window, SIZE, x - OFFSET, y);
        } else {
            centre_on(&self.window, SIZE, x, y - OFFSET);
        }
    }

    pub fn hide(&self) {
        self.window.orderOut(None);
    }
}

fn length(speed: f64) -> f64 {
    (SHORTEST + speed * 16.0).min(LONGEST)
}

// Layers count y from the bottom, scrolling counts it from the top.
fn arrow(vertical: bool, along: f64, length: f64) -> Retained<CGMutablePath> {
    let middle = SIZE / 2.0;
    let sign = if vertical {
        -along.signum()
    } else {
        along.signum()
    };
    let point = |forward: f64, aside: f64| {
        let (forward, aside) = (middle + sign * forward, middle + aside);
        if vertical {
            (aside, forward)
        } else {
            (forward, aside)
        }
    };
    let tip = length / 2.0;
    let path = CGMutablePath::new();
    let line = |points: &[(f64, f64)]| {
        for (index, &(x, y)) in points.iter().enumerate() {
            unsafe {
                if index == 0 {
                    CGMutablePath::move_to_point(Some(&path), std::ptr::null(), x, y);
                } else {
                    CGMutablePath::add_line_to_point(Some(&path), std::ptr::null(), x, y);
                }
            }
        }
    };
    line(&[point(-tip, 0.0), point(tip, 0.0)]);
    line(&[
        point(tip - HEAD, -HEAD),
        point(tip, 0.0),
        point(tip - HEAD, HEAD),
    ]);
    path.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_grows_with_speed_and_fits_the_window() {
        assert!(length(0.1) < length(2.0));
        assert!(length(100.0) + HEAD < SIZE);
    }
}
