//! Smooth VSync mouse-wheel interpolation for desktop `egui`.
//! Converts discrete Windows `WM_MOUSEWHEEL` (`MouseWheelUnit::Line`) jumps into silky
//! exponential-eased deltas that settle cleanly to 0% idle CPU.

use eframe::egui;

const LINE_PIXELS_FALLBACK: f32 = 48.0;
const SCROLL_SCALE: f32 = 1.45;
const MAX_RESIDUAL: f32 = 1600.0;
const DECAY_RATE: f32 = 18.0;
const SETTLE_EPS: f32 = 0.35;

#[derive(Debug, Default)]
pub struct SmoothWheelScroll {
    residual_y: f32,
}

impl SmoothWheelScroll {
    pub fn new() -> Self {
        Self { residual_y: 0.0 }
    }

    pub fn reset(&mut self) {
        self.residual_y = 0.0;
    }

    /// Accumulates discrete line-wheel input and feeds an eased delta back to `egui` this frame.
    pub fn process_input(&mut self, ctx: &egui::Context) {
        let keep_animating = ctx.input_mut(|i| {
            let mut line_delta_y = 0.0_f32;
            let mut saw_line_wheel = false;
            for ev in &i.events {
                if let egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta,
                    modifiers,
                } = ev
                {
                    if !modifiers.ctrl && !modifiers.command && !modifiers.shift && delta.y.abs() > 0.0 {
                        line_delta_y += delta.y;
                        saw_line_wheel = true;
                    }
                }
            }

            if saw_line_wheel {
                let raw_y = if i.raw_scroll_delta.y.abs() > 0.01 {
                    i.raw_scroll_delta.y
                } else {
                    line_delta_y * LINE_PIXELS_FALLBACK
                };
                // Suppress discrete jump for this frame and ease it across upcoming VSync frames.
                i.raw_scroll_delta.y = 0.0;
                i.smooth_scroll_delta.y = 0.0;
                self.push_delta(raw_y * SCROLL_SCALE);
            }

            let step = self.step(i.stable_dt);
            if step.abs() > 0.0 {
                i.smooth_scroll_delta.y += step;
                i.raw_scroll_delta.y += step;
            }
            self.residual_y.abs() > 0.0
        });

        if keep_animating {
            ctx.request_repaint();
        }
    }

    fn push_delta(&mut self, delta: f32) {
        // Instant snappy reversal when the user flips wheel direction.
        if self.residual_y != 0.0 && (self.residual_y > 0.0) != (delta > 0.0) {
            self.residual_y = 0.0;
        }
        self.residual_y = (self.residual_y + delta).clamp(-MAX_RESIDUAL, MAX_RESIDUAL);
    }

    fn step(&mut self, raw_dt: f32) -> f32 {
        if self.residual_y.abs() == 0.0 {
            return 0.0;
        }
        if self.residual_y.abs() <= SETTLE_EPS {
            let final_step = self.residual_y;
            self.residual_y = 0.0;
            return final_step;
        }
        let dt = raw_dt.clamp(0.001, 0.05);
        let frac = 1.0 - (-DECAY_RATE * dt).exp();
        let step = self.residual_y * frac;
        self.residual_y -= step;
        if self.residual_y.abs() <= SETTLE_EPS {
            let rem = self.residual_y;
            self.residual_y = 0.0;
            return step + rem;
        }
        step
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smooth_scroll_eases_and_settles() {
        let mut s = SmoothWheelScroll::new();
        s.push_delta(-120.0);
        let mut total = 0.0_f32;
        let mut first = 0.0_f32;
        for frame in 0..120 {
            let st = s.step(1.0 / 60.0);
            if frame == 0 {
                first = st;
            }
            total += st;
            if s.residual_y == 0.0 {
                break;
            }
        }
        assert!(first.abs() > 10.0 && first.abs() < 60.0, "first step should ease smoothly, got {first}");
        assert!((total + 120.0).abs() < 0.01, "total scrolled must match input, got {total}");
        assert_eq!(s.residual_y, 0.0, "residual must settle to zero");
    }

    #[test]
    fn test_smooth_scroll_instant_reversal() {
        let mut s = SmoothWheelScroll::new();
        s.push_delta(-200.0);
        let _ = s.step(1.0 / 60.0);
        assert!(s.residual_y < 0.0);
        s.push_delta(80.0);
        assert!((s.residual_y - 80.0).abs() < 0.01, "direction reversal must discard opposite residual");
        s.reset();
        assert_eq!(s.residual_y, 0.0);
    }
}
