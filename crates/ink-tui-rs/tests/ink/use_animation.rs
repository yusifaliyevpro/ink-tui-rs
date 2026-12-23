use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crate::support::*;
use ink_tui::Animation;

fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[component]
fn Counter(interval: u64, #[prop(default = true)] is_active: bool) -> Element {
    let animation = use_animation_with(AnimationOptions { interval: millis(interval), is_active });
    jsx! { <Text>{animation.frame}</Text> }
}

/// Shows frame, time and delta.
#[component]
fn Details(interval: u64, #[prop(default = true)] is_active: bool, slot: Option<Slot<Animation>>) -> Element {
    let animation = use_animation_with(AnimationOptions { interval: millis(interval), is_active });
    if let Some(slot) = slot {
        slot.set(animation);
    }
    jsx! { <Text>{animation.frame} "," {animation.time.as_millis()} "," {animation.delta.as_millis()}</Text> }
}

fn with_fps(element: Element, max_fps: u32) -> TestInstance {
    start_with(element, RenderOptions { debug: true, max_fps, ..RenderOptions::default() })
}

#[test]
fn frame_increments_over_time() {
    let app = start(jsx! { <Counter interval={50} /> });
    wait(20);
    assert_eq!(app.last_frame(), "0");
    wait(80);
    assert_eq!(app.last_frame(), "2");
}

#[test]
fn does_not_update_when_is_active_is_false() {
    let app = start(jsx! { <Counter isActive={false} interval={50} /> });
    wait(140);
    assert_eq!(app.last_frame(), "0");
}

#[component]
fn Dual(first: u64, second: u64) -> Element {
    let first = use_animation_with(AnimationOptions { interval: millis(first), is_active: true });
    let second = use_animation_with(AnimationOptions { interval: millis(second), is_active: true });
    jsx! { <Text>{first.frame} "," {second.frame}</Text> }
}

#[test]
fn multiple_animations_with_the_same_interval_stay_in_sync() {
    let app = start(jsx! { <Dual first={50} second={50} /> });
    wait(20);
    assert_eq!(app.last_frame(), "0,0");
    wait(100);
    assert_eq!(app.last_frame(), "2,2");
}

#[test]
fn multiple_animations_with_the_same_interval_share_one_timer() {
    let app = start(jsx! { <Dual first={50} second={50} /> });
    assert_eq!(timer_count(), 1);
    wait(100);
    assert_eq!(app.last_frame(), "2,2");
    assert_eq!(timer_count(), 1);
}

#[test]
fn animations_with_different_intervals_still_use_the_shared_timer() {
    let app = start(jsx! { <Dual first={50} second={80} /> });
    assert_eq!(timer_count(), 1);
    wait(170);
    assert_eq!(app.last_frame(), "3,2");
    assert_eq!(timer_count(), 1);
}

#[test]
fn shared_timer_is_cleaned_up_and_recreated_after_the_last_animation_unmounts() {
    let first = start(jsx! { <Counter interval={50} /> });
    assert_eq!(timer_count(), 1);
    first.unmount();
    assert_eq!(timer_count(), 0);
    let second = start(jsx! { <Counter interval={50} /> });
    assert_eq!(timer_count(), 1);
    wait(120);
    assert_eq!(second.last_frame(), "2");
    second.unmount();
    assert_eq!(timer_count(), 0);
}

fn maybe_dual(shows_second: bool, second_interval: u64) -> Element {
    jsx! {
        <Box>
            <Counter interval={50} />
            if shows_second { <Text>","</Text> }
            if shows_second { <Counter interval={second_interval} /> }
        </Box>
    }
}

fn keeps_running_after_the_other_unmounts(second_interval: u64) {
    let app = start(maybe_dual(true, second_interval));
    wait(120);
    assert!(app.last_frame().starts_with("2,"));
    app.rerender(maybe_dual(false, second_interval));
    assert_eq!(timer_count(), 1);
    wait(120);
    assert_eq!(app.last_frame(), "4");
    app.unmount();
    assert_eq!(timer_count(), 0);
}

cases! { keeps_running_after_the_other_unmounts:
    fn shared_timer_stays_alive_while_another_same_interval_animation_remains_mounted(50);
    fn shared_timer_stays_alive_while_another_different_interval_animation_remains_mounted(80);
}

#[test]
fn inactive_animations_do_not_start_the_shared_timer_until_one_becomes_active() {
    let animations = |is_first_active: bool| {
        jsx! {
            <Box>
                <Counter interval={50} isActive={is_first_active} />
                <Text>","</Text>
                <Counter interval={50} isActive={false} />
            </Box>
        }
    };
    let app = start(animations(false));
    assert_eq!(timer_count(), 0);
    wait(100);
    assert_eq!(app.last_frame(), "0,0");
    app.rerender(animations(true));
    assert_eq!(timer_count(), 1);
    wait(120);
    assert_eq!(app.last_frame(), "2,0");
    app.unmount();
    assert_eq!(timer_count(), 0);
}

#[test]
fn cleans_up_on_unmount() {
    let app = start(jsx! { <Counter interval={50} /> });
    wait(80);
    app.unmount();
    let writes = app.frames();
    wait(120);
    assert_eq!(app.frames(), writes);
}

#[test]
fn no_timer_leak_when_all_animations_are_inactive() {
    let app = start(jsx! { <Counter isActive={false} interval={50} /> });
    assert_eq!(timer_count(), 0);
    app.rerender(jsx! { <Counter isActive interval={50} /> });
    assert_eq!(timer_count(), 1);
    wait(120);
    assert_eq!(app.last_frame(), "2");
    app.rerender(jsx! { <Counter isActive={false} interval={50} /> });
    assert_eq!(timer_count(), 0);
    app.unmount();
    assert_eq!(timer_count(), 0);
}

#[test]
fn frame_catches_up_when_the_shared_timer_is_delayed() {
    let app = start(jsx! { <Counter interval={50} /> });
    // Something blocks the thread for a while.
    ink_tui::event_loop::clock::advance_without_running(millis(220));
    assert_eq!(app.last_frame(), "4");
}

#[test]
fn resets_frame_when_is_active_toggles_from_false_to_true() {
    let app = start(jsx! { <Counter isActive interval={50} /> });
    wait(130);
    assert_eq!(app.last_frame(), "2");
    app.rerender(jsx! { <Counter isActive={false} interval={50} /> });
    wait(50);
    app.rerender(jsx! { <Counter isActive interval={50} /> });
    assert_eq!(app.stdout.last_write(), "0");
    wait(120);
    assert_eq!(app.last_frame(), "2");
}

#[test]
fn resets_frame_when_interval_changes() {
    let app = start(jsx! { <Counter interval={50} /> });
    wait(130);
    assert_eq!(app.last_frame(), "2");
    app.rerender(jsx! { <Counter interval={200} /> });
    assert_eq!(app.stdout.last_write(), "0");
}

#[test]
fn time_and_delta_reset_to_0_when_interval_changes() {
    let app = with_fps(jsx! { <Details interval={50} /> }, 120);
    wait(200);
    assert_eq!(app.last_frame(), "4,200,50");
    app.rerender(jsx! { <Details interval={200} /> });
    assert_eq!(app.stdout.last_write(), "0,0,0");
}

#[test]
fn time_and_delta_reset_to_0_when_animation_is_resumed() {
    let app = with_fps(jsx! { <Details isActive interval={50} /> }, 120);
    wait(200);
    assert_eq!(app.last_frame(), "4,200,50");
    app.rerender(jsx! { <Details isActive={false} interval={50} /> });
    app.rerender(jsx! { <Details isActive interval={50} /> });
    assert_eq!(app.stdout.last_write(), "0,0,0");
}

#[test]
fn different_intervals_advance_at_different_rates() {
    let app = start(jsx! { <Dual first={50} second={200} /> });
    wait(300);
    assert_eq!(app.last_frame(), "6,1");
}

#[component]
fn DefaultInterval() -> Element {
    jsx! { <Text>{use_animation().frame}</Text> }
}

#[test]
fn defaults_to_100ms_interval() {
    let app = with_fps(jsx! { <DefaultInterval /> }, 120);
    assert_eq!(app.last_frame(), "0");
    wait(250);
    assert_eq!(app.last_frame(), "2");
}

#[test]
fn clamps_oversized_finite_interval_to_the_timer_maximum() {
    let app = with_fps(jsx! { <Counter interval={u64::MAX} /> }, 120);
    wait(1000);
    assert_eq!(app.last_frame(), "0");
}

#[test]
fn clamps_zero_interval_to_1ms() {
    let app = with_fps(jsx! { <Counter interval={0} /> }, 1000);
    assert_eq!(app.last_frame(), "0");
    wait(5);
    assert_eq!(app.last_frame(), "5");
}

#[test]
fn max_fps_does_not_speed_up_animation_state() {
    let app = with_fps(jsx! { <Counter interval={8} /> }, 120);
    wait(25);
    assert_eq!(app.last_frame(), "3");
}

#[component]
fn CountingRenders(count: Rc<Cell<usize>>) -> Element {
    count.set(count.get() + 1);
    let animation = use_animation_with(AnimationOptions { interval: millis(10), is_active: true });
    jsx! { <Text>{animation.frame}</Text> }
}

#[test]
fn low_max_fps_caps_animation_rerenders() {
    let count = Rc::new(Cell::new(0));
    let options = RenderOptions { max_fps: 1, ..RenderOptions::default() };
    let _app = start_with(jsx! { <CountingRenders count={count} /> }, options);
    assert_eq!(count.get(), 1);
    wait(35);
    assert_eq!(count.get(), 1);
    wait(1000);
    assert_eq!(count.get(), 2);
}

#[test]
fn max_fps_0_does_not_affect_animation_cadence() {
    let app = with_fps(jsx! { <Counter interval={8} /> }, 0);
    wait(25);
    assert_eq!(app.last_frame(), "3");
}

#[test]
fn delta_accounts_for_throttled_ticks() {
    let slot = Slot::new();
    let options = RenderOptions { max_fps: 5, ..RenderOptions::default() };
    let _app = start_with(jsx! { <Details interval={20} slot={slot} /> }, options);
    assert_eq!(slot.get().delta, Duration::ZERO);
    // Ten ticks fall into one frame of 200 milliseconds.
    wait(350);
    assert_eq!(slot.get().delta, millis(200));
}

#[test]
fn pausing_animation_stops_ticks_before_the_next_frame() {
    let app = with_fps(jsx! { <Counter isActive interval={8} /> }, 120);
    wait(25);
    assert_eq!(app.last_frame(), "3");
    app.rerender(jsx! { <Counter isActive={false} interval={8} /> });
    assert_eq!(app.stdout.last_write(), "3");
    wait(25);
    assert_eq!(app.last_frame(), "3");
}

#[test]
fn changing_interval_unsubscribes_stale_ticks_before_reset() {
    let app = with_fps(jsx! { <Counter interval={8} /> }, 120);
    wait(25);
    assert_eq!(app.last_frame(), "3");
    app.rerender(jsx! { <Counter interval={200} /> });
    assert_eq!(app.stdout.last_write(), "0");
    wait(17);
    assert_eq!(app.last_frame(), "0");
}

#[test]
fn animations_advance_in_debug_mode_when_interactive_is_false() {
    let options =
        RenderOptions { debug: true, interactive: Some(false), max_fps: 120, ..RenderOptions::default() };
    let app = start_with(jsx! { <Counter interval={8} /> }, options);
    assert_eq!(app.last_frame(), "0");
    wait(25);
    assert_eq!(app.last_frame(), "3");
}

/// Mounts or activates a second animation after 20 milliseconds.
#[component]
fn Delayed(mounts_late: bool) -> Element {
    let (shows_second, set_shows_second) = use_state(|| false);
    use_effect(
        move || {
            let timer = set_timeout(move || set_shows_second.set(true), millis(20));
            move || timer.clear()
        },
        (),
    );
    jsx! {
        <Box>
            <Counter interval={20} />
            <Text>","</Text>
            if mounts_late && !shows_second {
                <Text>"-"</Text>
            } else {
                <Counter interval={20} isActive={shows_second} />
            }
        </Box>
    }
}

fn starts_from_zero(mounts_late: bool) {
    let app = start(jsx! { <Delayed mountsLate={mounts_late} /> });
    wait(25);
    assert_eq!(app.last_frame(), "1,0");
    wait(40);
    assert_eq!(app.last_frame(), "3,2");
}

cases! { starts_from_zero:
    fn newly_mounted_animations_do_not_inherit_elapsed_time(true);
    fn newly_activated_animations_do_not_inherit_elapsed_time(false);
}

#[test]
fn rerendering_with_the_same_interval_does_not_reset_the_frame() {
    let app = with_fps(jsx! { <Counter interval={20} /> }, 120);
    wait(50);
    assert_eq!(app.last_frame(), "2");
    app.rerender(jsx! { <Counter interval={20} /> });
    assert_eq!(app.stdout.last_write(), "2");
}

#[test]
fn time_increases_with_each_tick() {
    let slot = Slot::new();
    let _app = start(jsx! { <Details interval={50} slot={slot} /> });
    assert_eq!(slot.get().time, Duration::ZERO);
    wait(80);
    assert_eq!(slot.get().time, millis(50));
    wait(80);
    assert_eq!(slot.get().time, millis(150));
}

#[test]
fn delta_approximates_interval_on_each_tick() {
    let slot = Slot::new();
    let _app = start(jsx! { <Details interval={50} slot={slot} /> });
    assert_eq!(slot.get().delta, Duration::ZERO);
    wait(80);
    assert_eq!(slot.get().delta, millis(50));
    wait(80);
    assert_eq!(slot.get().delta, millis(50));
}

#[test]
fn reset_resets_frame_time_and_delta_to_0() {
    let slot = Slot::new();
    let app = with_fps(jsx! { <Details interval={50} slot={slot} /> }, 120);
    wait(200);
    assert_eq!(app.last_frame(), "4,200,50");
    slot.get().reset();
    wait(1);
    assert_eq!(app.last_frame(), "0,0,0");
    wait(100);
    assert_eq!(app.last_frame(), "2,100,50");
}

/// `reset` is a method here. What has to stay the same is the animation it belongs to, so an old
/// one has to work as well as the latest.
#[test]
fn reset_is_a_stable_function_reference() {
    let slot = Slot::new();
    let app = start(jsx! { <Details interval={50} slot={slot} /> });
    let first = slot.get();
    app.rerender(jsx! { <Details interval={50} slot={slot} /> });
    wait(100);
    assert_eq!(app.last_frame(), "2,100,50");
    first.reset();
    assert_eq!(app.last_frame(), "0,0,0");
}

#[test]
fn reset_clears_paused_animation_values_without_resuming() {
    let slot = Slot::new();
    let app = with_fps(jsx! { <Details isActive interval={50} slot={slot} /> }, 120);
    wait(200);
    assert_eq!(app.last_frame(), "4,200,50");
    app.rerender(jsx! { <Details isActive={false} interval={50} slot={slot} /> });
    slot.get().reset();
    wait(1);
    assert_eq!(app.last_frame(), "0,0,0");
    wait(100);
    assert_eq!(app.last_frame(), "0,0,0");
    app.rerender(jsx! { <Details isActive interval={50} slot={slot} /> });
    assert_eq!(app.last_frame(), "0,0,0");
    wait(100);
    assert_eq!(app.last_frame(), "2,100,50");
}

#[component]
fn MaybeSuspending(interval: u64, data: Option<Resource<()>>) -> Result<Element> {
    let animation = use_animation_with(AnimationOptions { interval: millis(interval), is_active: true });
    if let Some(data) = data {
        data.read()?;
    }
    Ok(jsx! { <Text>{animation.frame}</Text> })
}

#[test]
fn concurrent_aborted_renders_do_not_suppress_interval_reset() {
    let pending = Resource::<()>::pending();
    let example = |interval: u64, data: Option<Resource<()>>| {
        jsx! {
            <Suspense fallback={<Text>"loading"</Text>}>
                <MaybeSuspending interval={interval} data={data} />
            </Suspense>
        }
    };
    let app = start_concurrent(example(50, None));
    wait(130);
    assert_eq!(app.last_frame(), "2");
    app.rerender(example(200, Some(pending)));
    assert_eq!(app.last_frame(), "loading");
    app.rerender(example(200, None));
    assert_eq!(app.last_frame(), "0");
    wait(260);
    assert_eq!(app.last_frame(), "1");
}

#[test]
fn unmount_before_first_tick_cleans_up_without_error() {
    let app = start(jsx! { <Counter interval={50} /> });
    assert_eq!(app.last_frame(), "0");
    assert_eq!(timer_count(), 1);
    app.unmount();
    assert_eq!(timer_count(), 0);
    let count = app.frames().len();
    wait(200);
    assert_eq!(app.frames().len(), count);
}

#[test]
fn frame_resets_to_0_on_each_resume_across_multiple_cycles() {
    let app = with_fps(jsx! { <Counter isActive interval={50} /> }, 120);
    for _ in 0..3 {
        wait(120);
        assert_eq!(app.last_frame(), "2");
        app.rerender(jsx! { <Counter isActive={false} interval={50} /> });
        app.rerender(jsx! { <Counter isActive interval={50} /> });
        assert_eq!(app.stdout.last_write(), "0");
    }
}

#[test]
fn is_active_false_from_mount_never_starts_a_timer_or_advances_the_frame() {
    let app = start(jsx! { <Counter isActive={false} interval={50} /> });
    assert_eq!(timer_count(), 0);
    wait(500);
    assert_eq!(timer_count(), 0);
    assert_eq!(app.last_frame(), "0");
}

#[component]
fn SuspendsInTransition(slot: Slot<SetState<Option<Resource<()>>>>) -> Element {
    let (data, set_data) = use_state(|| None);
    slot.set(set_data);
    let interval = if data.is_some() { 200 } else { 50 };
    jsx! {
        <Suspense fallback={<Text>"loading"</Text>}>
            <MaybeSuspending interval={interval} data={data} />
        </Suspense>
    }
}

#[test]
fn suspended_transitions_do_not_reset_the_committed_animation_before_commit() {
    let slot = Slot::new();
    let app = start_concurrent(jsx! { <SuspendsInTransition slot={slot} /> });
    wait(130);
    assert_eq!(app.last_frame(), "2");
    start_transition(|| slot.get().set(Some(Resource::pending())));
    assert_eq!(app.last_frame(), "2");
    wait(120);
    assert_eq!(app.last_frame(), "5");
}
