use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crate::app::use_app;
use crate::event_loop::TIMER_PRECISION;
use crate::runtime::{SetState, use_layout_effect, use_ref, use_state};

const DEFAULT_INTERVAL: Duration = Duration::from_millis(100);
const MIN_INTERVAL: f64 = 1.0;
/// The longest that timers in JavaScript can wait.
const MAX_INTERVAL: f64 = 2_147_483_647.0;

/// Options for [`use_animation_with`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AnimationOptions {
    /// Time between two frames.
    pub interval: Duration,
    /// Whether the animation runs. It starts over when this becomes true again.
    pub is_active: bool,
}

impl Default for AnimationOptions {
    fn default() -> Self {
        Self { interval: DEFAULT_INTERVAL, is_active: true }
    }
}

/// The current state of an animation. Returned by [`use_animation`].
#[derive(Clone, Copy, PartialEq)]
pub struct Animation {
    /// Goes up by one per interval, for example to pick a frame of a spinner.
    pub frame: usize,
    /// Time since the animation started.
    pub time: Duration,
    /// Time since the last rendered frame, for movement that depends on speed.
    pub delta: Duration,
    set_state: SetState<State>,
    set_reset_count: SetState<u32>,
}

impl Animation {
    /// Start over from zero.
    pub fn reset(self) {
        self.set_state.set(State::default());
        self.set_reset_count.update(|count| count.wrapping_add(1));
    }
}

/// `time` and `delta` are in milliseconds.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct State {
    frame: usize,
    time: f64,
    delta: f64,
}

/// Animate a component, with 10 frames per second.
///
/// ```
/// use ink_tui::prelude::*;
///
/// #[component]
/// fn Spinner() -> Element {
///     const FRAMES: [&str; 4] = ["|", "/", "-", "\\"];
///     let animation = use_animation();
///     jsx! { <Text>{FRAMES[animation.frame % FRAMES.len()]}</Text> }
/// }
/// ```
///
/// All animations share a timer and are rendered together.
pub fn use_animation() -> Animation {
    use_animation_with(AnimationOptions::default())
}

/// Like [`use_animation`], with options.
///
/// ```
/// # use ink_tui::prelude::*;
/// # use std::time::Duration;
/// # #[component]
/// # fn Example() -> Element {
/// let options = AnimationOptions { interval: Duration::from_millis(80), ..AnimationOptions::default() };
/// let animation = use_animation_with(options);
/// # jsx! {}
/// # }
/// ```
pub fn use_animation_with(options: AnimationOptions) -> Animation {
    let AnimationOptions { interval, is_active } = options;
    let interval = (interval.as_secs_f64() * 1000.0).clamp(MIN_INTERVAL, MAX_INTERVAL);
    let app = use_app();
    let (reset_count, set_reset_count) = use_state(|| 0);
    let (state, set_state) = use_state(State::default);
    let settings = (is_active, interval, reset_count);
    let last_settings = use_ref(settings);
    // The effect that starts over runs after this render, which has to show zeros already.
    let starts_over = is_active && last_settings.current() != settings;

    let next_render = use_ref(0.0);
    let last_render = use_ref(0.0);
    use_layout_effect(
        move || {
            let ink = app.ink().filter(|_| is_active)?;
            set_state.set(State::default());
            let throttle = ink.render_throttle;
            // Known only after subscribing. The first tick comes later.
            let start = Rc::new(Cell::new(0.0));
            let origin = Rc::clone(&start);
            let on_tick = move |now: f64| {
                // Frames that would not be shown are left out.
                if throttle > 0.0 && now < next_render.current() - TIMER_PRECISION {
                    return;
                }
                let time = now - origin.get();
                let delta = now - last_render.current();
                last_render.set(now);
                next_render.set(now + throttle);
                set_state.set(State {
                    frame: ((time + TIMER_PRECISION) / interval).floor() as usize,
                    time,
                    delta,
                });
            };
            let (id, start_time) = ink.animations.subscribe(Rc::new(on_tick), interval);
            start.set(start_time);
            last_render.set(start_time);
            next_render.set(start_time + throttle);
            Some(move || ink.animations.unsubscribe(id))
        },
        (settings, app),
    );
    use_layout_effect(move || last_settings.set(settings), settings);

    let State { frame, time, delta } = if starts_over { State::default() } else { state };
    let duration = |millis: f64| Duration::from_secs_f64(millis.max(0.0) / 1000.0);
    Animation { frame, time: duration(time), delta: duration(delta), set_state, set_reset_count }
}
