//! Where the view sits over the history.
//!
//! The view scrolls, and the emulator is told where it landed. Both have to agree, because
//! selection, mouse reporting and search all speak in grid coordinates while the view speaks in
//! pixels.

pub use crate::core::command::ScrollRequest;
use std::time::Duration;

/// How much of a fling's speed survives one second, matching `zgui-scroll`.
const MOMENTUM_REMAINING_PER_SECOND: f64 = 0.002;

/// Speed below which a fling stops, in pixels per second, matching `zgui-scroll`.
const MOMENTUM_STOP_SPEED: f64 = 1.0;

/// Gap between gesture samples after which the previous velocity is stale, in seconds.
const SAMPLE_STALE: f64 = 0.1;

/// Gap shorter than this is treated as coalesced and accumulated before measuring speed, in seconds.
const SAMPLE_COALESCED: f64 = 0.001;

/// Delta smaller than this is ignored when sampling gesture velocity, in pixels.
const SAMPLE_NEGLIGIBLE: f64 = 0.01;

/// Velocity and sampling state for vertical touchpad momentum scrolling.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TouchMomentum {
    /// Running coast velocity, in pixels per second.
    velocity_y: f64,
    /// If true, a fling is currently coasting.
    coasting: bool,
    /// Smoothed gesture velocity while fingers are down, in pixels per second.
    sample_vy: f64,
    /// Accumulated deltas from coalesced events arriving within `SAMPLE_COALESCED`.
    pending_dy: f64,
    /// Timestamp of the last non-zero gesture sample.
    last_sample: Option<Duration>,
    /// If true, `sample_vy` contains a measured sample.
    sampled: bool,
}

impl TouchMomentum {
    /// Stops any active momentum coast.
    pub(crate) fn stop(&mut self) {
        self.coasting = false;
        self.velocity_y = 0.0;
    }

    /// Begins a new touchpad gesture, cancelling any running coast and clearing prior samples.
    pub(crate) fn begin_gesture(&mut self) {
        self.stop();
        self.reset_samples();
    }

    /// Clears touchpad velocity samples without cancelling a coast.
    pub(crate) fn reset_samples(&mut self) {
        self.sample_vy = 0.0;
        self.pending_dy = 0.0;
        self.last_sample = None;
        self.sampled = false;
    }

    /// Records a touchpad vertical pixel delta `dy` arriving at `at`.
    pub(crate) fn record_gesture_delta(&mut self, dy: f64, at: Duration) {
        // A lift or idle report carries no movement; averaging it in would halve the release speed.
        if dy.abs() < SAMPLE_NEGLIGIBLE {
            return;
        }
        let Some(last) = self.last_sample.replace(at) else {
            return;
        };
        let gap = at.saturating_sub(last).as_secs_f64();
        if gap > SAMPLE_STALE {
            self.sample_vy = 0.0;
            self.pending_dy = 0.0;
            self.sampled = false;
            return;
        }
        if gap < SAMPLE_COALESCED {
            self.pending_dy += dy;
            self.last_sample = Some(last);
            return;
        }
        let total_dy = self.pending_dy + dy;
        self.pending_dy = 0.0;
        let weight = if self.sampled { 0.5 } else { 0.0 };
        self.sampled = true;
        self.sample_vy = weight * self.sample_vy + (1.0 - weight) * total_dy / gap;
    }

    /// Ends the current touchpad gesture and starts coasting if the release velocity is fresh.
    ///
    /// Returns `true` if a coast was started.
    pub(crate) fn end_gesture(&mut self, at: Duration, coast: bool) -> bool {
        let fresh = self
            .last_sample
            .is_some_and(|last| at.saturating_sub(last).as_secs_f64() <= SAMPLE_STALE);
        let vy = self.sample_vy;
        let sampled = self.sampled;
        self.reset_samples();
        if !coast || !sampled || !fresh || vy.abs() < MOMENTUM_STOP_SPEED {
            return false;
        }
        self.velocity_y = vy;
        self.coasting = true;
        true
    }

    /// Advances an active momentum coast by `dt` seconds.
    ///
    /// Returns the vertical pixel delta to scroll and whether the coast still needs another frame.
    pub(crate) fn step(&mut self, dt: f64) -> (f64, bool) {
        if !self.coasting {
            return (0.0, false);
        }
        let factor = MOMENTUM_REMAINING_PER_SECOND.powf(dt);
        let travelled = if dt > 0.0 {
            (1.0 - factor) / -MOMENTUM_REMAINING_PER_SECOND.ln()
        } else {
            0.0
        };
        let dy = self.velocity_y * travelled;
        self.velocity_y *= factor;
        if self.velocity_y.abs() < MOMENTUM_STOP_SPEED {
            self.stop();
            return (dy, false);
        }
        (dy, true)
    }
}

/// Where the view sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ScrollState {
    /// How many lines above the newest one the view starts. Zero is the bottom.
    pub display_offset: usize,
    /// How many lines of history the grid holds.
    pub history: usize,
    /// How many lines the screen has.
    pub screen_lines: usize,
}

impl ScrollState {
    /// Whether the view is showing the newest line.
    pub fn is_at_bottom(&self) -> bool {
        self.display_offset == 0
    }

    /// How many lines the grid holds, history and screen together.
    pub fn total_lines(&self) -> usize {
        self.history + self.screen_lines
    }

    /// How far the view can be scrolled back.
    pub fn max_offset(&self) -> usize {
        self.history
    }

    /// Which line of the whole grid the view starts at, counting from the oldest.
    pub fn first_visible(&self) -> usize {
        self.history.saturating_sub(self.display_offset)
    }
}

/// Whether the view still follows the newest line, after it moved.
///
/// The terminal moves the view only because the content grew, and only ever toward the newest
/// line. A person moves it for their own reasons, in either direction. Telling the two apart is
/// what lets a terminal stay at the bottom while a program writes, and stay where it is put when
/// somebody drags the bar.
///
/// Going by the offset alone would not do: a view told to go further than the content reaches is
/// put where the content ends instead, and that correction looks exactly like a person scrolling.
pub fn follows_after(
    following: bool,
    offset: f32,
    previous: f32,
    bottom: f32,
    content_grew: bool,
) -> bool {
    let at_bottom = offset >= bottom - 1.0;
    let moved = (offset - previous).abs() > 0.5;
    // Toward the older lines is a person's doing whatever else happened.
    let moved_back = offset < previous - 0.5;

    if (moved && !content_grew) || moved_back {
        return at_bottom;
    }
    following || at_bottom
}

/// How a wheel event is answered.
///
/// A program that reads the mouse gets the notches, unless the shift key says the person meant
/// the view rather than the program. Otherwise a full-screen program moves through its own
/// history with the arrow keys, and everything else scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelAction {
    /// Move the view by this many lines, up when positive.
    Scroll(i32),
    /// Report the notches to the program.
    Report(i32),
    /// Send this many arrow keys to the program.
    Arrows(i32),
}

/// What a wheel event should do.
pub fn wheel_action(
    lines: i32,
    shift: bool,
    mode: alacritty_terminal::term::TermMode,
) -> WheelAction {
    use alacritty_terminal::term::TermMode;

    if lines == 0 {
        return WheelAction::Scroll(0);
    }
    // Shift is the way past a program that has taken the mouse.
    if !shift && mode.intersects(TermMode::MOUSE_MODE) {
        return WheelAction::Report(lines);
    }
    if !shift && mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        return WheelAction::Arrows(lines);
    }
    WheelAction::Scroll(lines)
}

/// How many lines a wheel movement of `pixels` covers, keeping what is left over.
///
/// A trackpad reports fractions of a line. Dropping them would make a slow drag move nothing at
/// all, so what is left over is kept for the next event.
pub fn lines_from_pixels(pixels: f32, cell_height: f32, remainder: &mut f32) -> i32 {
    if cell_height <= 0.0 {
        return 0;
    }
    let total = *remainder + pixels / cell_height;
    let lines = total.trunc();
    *remainder = total - lines;
    lines as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::term::TermMode;

    #[test]
    fn a_program_reading_the_mouse_gets_the_notches() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(wheel_action(3, false, mode), WheelAction::Report(3));
    }

    #[test]
    fn shift_reaches_past_a_program_that_took_the_mouse() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        assert_eq!(wheel_action(3, true, mode), WheelAction::Scroll(3));
    }

    #[test]
    fn a_full_screen_program_is_sent_arrow_keys() {
        let mode = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
        assert_eq!(wheel_action(2, false, mode), WheelAction::Arrows(2));
    }

    #[test]
    fn ordinary_output_scrolls_the_view() {
        assert_eq!(
            wheel_action(2, false, TermMode::default()),
            WheelAction::Scroll(2)
        );
    }

    #[test]
    fn a_trackpad_keeps_what_is_left_over() {
        let mut remainder = 0.0;
        assert_eq!(lines_from_pixels(8.0, 20.0, &mut remainder), 0);
        assert_eq!(lines_from_pixels(8.0, 20.0, &mut remainder), 0);
        // Three small movements add up to more than one line.
        assert_eq!(lines_from_pixels(8.0, 20.0, &mut remainder), 1);
    }

    #[test]
    fn output_alone_keeps_the_view_following() {
        // The content grew and the terminal moved the view along with it. Nobody scrolled.
        assert!(follows_after(true, 500.0, 400.0, 500.0, true));
    }

    #[test]
    fn a_view_put_short_of_the_end_keeps_following() {
        // What a view told to go further than the content reaches looks like. Reading this as a
        // person scrolling is what stopped a terminal following its own output.
        assert!(follows_after(true, 460.0, 400.0, 500.0, true));
    }

    #[test]
    fn dragging_the_bar_upward_stops_the_view_following() {
        // The case the wheel does not cover: the content is the same size, so the movement is a
        // person's, whichever way it went.
        assert!(!follows_after(true, 200.0, 500.0, 500.0, false));
    }

    #[test]
    fn dragging_upward_stops_it_following_even_while_a_program_writes() {
        // The terminal never moves the view toward the older lines, so this is a person.
        assert!(!follows_after(true, 200.0, 500.0, 600.0, true));
    }

    #[test]
    fn coming_back_to_the_bottom_starts_it_following_again() {
        assert!(follows_after(false, 500.0, 200.0, 500.0, false));
    }

    #[test]
    fn a_view_left_where_it_was_stays_as_it_was() {
        assert!(!follows_after(false, 200.0, 200.0, 500.0, false));
        assert!(follows_after(true, 500.0, 500.0, 500.0, false));
    }

    #[test]
    fn the_bottom_of_the_history_is_offset_zero() {
        let state = ScrollState {
            display_offset: 0,
            history: 100,
            screen_lines: 24,
        };
        assert!(state.is_at_bottom());
        assert_eq!(state.total_lines(), 124);
        assert_eq!(state.first_visible(), 100);
    }

    #[test]
    fn touchpad_flick_coasts_and_stops() {
        let mut momentum = TouchMomentum::default();
        let t0 = Duration::ZERO;
        momentum.begin_gesture();
        momentum.record_gesture_delta(20.0, t0);
        momentum.record_gesture_delta(20.0, t0 + Duration::from_millis(16));
        assert!(momentum.end_gesture(t0 + Duration::from_millis(24), true));

        let mut total = 0.0;
        let mut frames = 0;
        loop {
            let (dy, running) = momentum.step(1.0 / 60.0);
            total += dy;
            frames += 1;
            if !running || frames > 600 {
                break;
            }
        }
        assert!(total > 0.0);
        assert!(frames < 600);
    }

    #[test]
    fn coalesced_deltas_accumulate_into_velocity() {
        let mut momentum = TouchMomentum::default();
        let t0 = Duration::ZERO;
        momentum.begin_gesture();
        momentum.record_gesture_delta(10.0, t0);
        momentum.record_gesture_delta(10.0, t0 + Duration::from_micros(200));
        momentum.record_gesture_delta(10.0, t0 + Duration::from_millis(10));
        assert!(momentum.end_gesture(t0 + Duration::from_millis(16), true));
        assert!((momentum.velocity_y - 2000.0).abs() < 1.0);
    }

    #[test]
    fn resting_before_lift_does_not_coast() {
        let mut momentum = TouchMomentum::default();
        let t0 = Duration::ZERO;
        momentum.begin_gesture();
        momentum.record_gesture_delta(20.0, t0);
        momentum.record_gesture_delta(20.0, t0 + Duration::from_millis(16));
        assert!(!momentum.end_gesture(t0 + Duration::from_millis(200), true));
    }

    #[test]
    fn platform_momentum_disables_coast() {
        let mut momentum = TouchMomentum::default();
        let t0 = Duration::ZERO;
        momentum.begin_gesture();
        momentum.record_gesture_delta(20.0, t0);
        momentum.record_gesture_delta(20.0, t0 + Duration::from_millis(16));
        assert!(!momentum.end_gesture(t0 + Duration::from_millis(24), false));
    }
}
