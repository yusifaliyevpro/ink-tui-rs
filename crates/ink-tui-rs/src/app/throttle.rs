//! Port of `throttle` from es-toolkit, with calls at both the start and the end of the wait.

use std::cell::Cell;
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::event_loop::{Timer, now, set_timeout};

/// A timer can seem to be early by this much, and must not be set again for the rest.
const ROUNDING_ERROR: f64 = 1e-6;

/// Runs a function at most once per `wait`. Calls in between are combined into one at the end.
pub struct Throttle {
    this: Weak<Self>,
    run: Box<dyn Fn()>,
    /// In milliseconds.
    wait: f64,
    timer: Cell<Option<Timer>>,
    is_pending: Cell<bool>,
    last_call: Cell<Option<f64>>,
    last_run: Cell<Option<f64>>,
}

impl Throttle {
    pub fn new(wait: f64, run: impl Fn() + 'static) -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            run: Box::new(run),
            wait,
            timer: Cell::default(),
            is_pending: Cell::default(),
            last_call: Cell::default(),
            last_run: Cell::default(),
        })
    }

    fn is_due(&self, now: f64) -> bool {
        let has_waited =
            |since: Option<f64>| since.is_none_or(|since| now - since >= self.wait - ROUNDING_ERROR);
        has_waited(self.last_call.get()) || has_waited(self.last_run.get())
    }

    fn schedule(&self, wait: f64) {
        let this = Weak::clone(&self.this);
        let on_timer = move || {
            if let Some(this) = this.upgrade() {
                this.on_timer();
            }
        };
        self.timer.set(Some(set_timeout(on_timer, Duration::from_secs_f64(wait.max(0.0) / 1000.0))));
    }

    fn on_timer(&self) {
        let now = now();
        if self.is_due(now) {
            self.flush();
            return;
        }
        let elapsed = |since: Option<f64>| since.map_or(self.wait, |since| now - since);
        self.schedule(
            (self.wait - elapsed(self.last_call.get())).min(self.wait - elapsed(self.last_run.get())),
        );
    }

    fn run_now(&self) {
        self.is_pending.set(false);
        self.last_run.set(Some(now()));
        (self.run)();
    }

    pub fn call(&self) {
        let now = now();
        let is_due = self.is_due(now);
        self.is_pending.set(true);
        self.last_call.set(Some(now));
        match self.timer.get() {
            None => {
                self.schedule(self.wait);
                if is_due {
                    self.run_now();
                }
            }
            Some(timer) if is_due => {
                timer.clear();
                self.schedule(self.wait);
                self.run_now();
            }
            Some(_) => {}
        }
    }

    /// Run a pending call right away.
    pub fn flush(&self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
            if self.is_pending.get() {
                self.run_now();
            }
        }
    }

    pub fn cancel(&self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }
        self.is_pending.set(false);
        self.last_call.set(None);
        self.last_run.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_loop::clock;

    #[test]
    fn runs_at_the_start_and_the_end_of_the_wait() {
        clock::freeze();
        let count = Rc::new(Cell::new(0));
        let counter = Rc::clone(&count);
        let throttle = Throttle::new(30.0, move || counter.set(counter.get() + 1));
        throttle.call();
        assert_eq!(count.get(), 1);
        throttle.call();
        throttle.call();
        assert_eq!(count.get(), 1);
        clock::advance(Duration::from_millis(30));
        assert_eq!(count.get(), 2);
        clock::advance(Duration::from_millis(100));
        assert_eq!(count.get(), 2, "nothing was pending");
        throttle.call();
        assert_eq!(count.get(), 3);
        throttle.call();
        throttle.flush();
        assert_eq!(count.get(), 4);
        throttle.call();
        throttle.cancel();
        clock::advance(Duration::from_millis(100));
        assert_eq!(count.get(), 4, "cancelled");
    }
}
