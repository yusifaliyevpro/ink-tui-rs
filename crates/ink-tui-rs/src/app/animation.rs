//! One timer for all animations, so that they are rendered together.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::event_loop::{TIMER_PRECISION, Timer, now, set_timeout};

struct Subscriber {
    id: u64,
    on_tick: Rc<dyn Fn(f64)>,
    interval: f64,
    start: f64,
    due: f64,
}

#[derive(Default)]
struct State {
    subscribers: RefCell<Vec<Subscriber>>,
    next_id: Cell<u64>,
    timer: Cell<Option<Timer>>,
}

/// All times are in milliseconds, as given by [`now`].
#[derive(Default)]
pub(crate) struct Animations(Rc<State>);

impl Animations {
    /// Call `on_tick` with the current time every `interval`. Returns an id and the start time.
    pub fn subscribe(&self, on_tick: Rc<dyn Fn(f64)>, interval: f64) -> (u64, f64) {
        let start = now();
        let id = self.0.next_id.replace(self.0.next_id.get() + 1);
        let subscriber = Subscriber { id, on_tick, interval, start, due: start + interval };
        self.0.subscribers.borrow_mut().push(subscriber);
        self.0.schedule();
        (id, start)
    }

    pub fn unsubscribe(&self, id: u64) {
        let removed: Vec<Subscriber> =
            self.0.subscribers.borrow_mut().extract_if(.., |subscriber| subscriber.id == id).collect();
        drop(removed);
        self.0.schedule();
    }

    pub fn stop(&self) {
        self.0.clear_timer();
    }
}

impl State {
    fn clear_timer(&self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }
    }

    /// Wake up for whichever animation is due next. The others skip that tick.
    fn schedule(self: &Rc<Self>) {
        self.clear_timer();
        let due = self.subscribers.borrow().iter().map(|subscriber| subscriber.due).reduce(f64::min);
        let Some(due) = due else { return };
        let this = Rc::downgrade(self);
        let on_timer = move || {
            if let Some(this) = Weak::upgrade(&this) {
                this.tick();
            }
        };
        let delay = Duration::from_secs_f64((due - now()).max(0.0) / 1000.0);
        self.timer.set(Some(set_timeout(on_timer, delay)));
    }

    fn tick(self: &Rc<Self>) {
        self.timer.set(None);
        let now = now();
        let is_due = |subscriber: &&Subscriber| now >= subscriber.due - TIMER_PRECISION;
        let due: Vec<(u64, Rc<dyn Fn(f64)>)> =
            self.subscribers.borrow().iter().filter(is_due).map(|s| (s.id, Rc::clone(&s.on_tick))).collect();
        for (id, on_tick) in due {
            // An earlier callback may have stopped this one.
            if self.subscribers.borrow().iter().any(|subscriber| subscriber.id == id) {
                on_tick(now);
            }
            if let Some(subscriber) = self.subscribers.borrow_mut().iter_mut().find(|s| s.id == id) {
                // Counted from the start, so that late ticks catch up.
                let frames = ((now - subscriber.start + TIMER_PRECISION) / subscriber.interval).floor() + 1.0;
                subscriber.due = subscriber.start + frames * subscriber.interval;
            }
        }
        self.schedule();
    }
}
