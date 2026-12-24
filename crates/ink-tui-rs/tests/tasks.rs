//! Effects that return a task cancel it when they run again.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ink_tui::prelude::*;
use ink_tui::testing;

type Log = Shared<RefCell<Vec<String>>>;

/// Searching takes longer for shorter texts, so answers arrive in the wrong order.
#[component]
fn Search(query: String, finished: Log) -> Element {
    let (result, set_result) = use_state(String::new);
    let wanted = query.clone();
    use_effect(
        move || {
            spawn(async move {
                sleep(Duration::from_millis(500 / wanted.len() as u64)).await;
                finished.borrow_mut().push(wanted.clone());
                set_result.set(wanted);
            })
        },
        [query],
    );
    jsx! { <Text>{result}</Text> }
}

fn search(query: &str, finished: &Rc<RefCell<Vec<String>>>) -> Element {
    jsx! { <Search query={query} finished={Shared::from(Rc::clone(finished))} /> }
}

#[test]
fn an_old_answer_never_replaces_a_newer_one() {
    let finished = Rc::new(RefCell::new(Vec::new()));
    let app = testing::render(search("c", &finished));
    testing::advance(Duration::from_millis(10));
    app.rerender(search("crab", &finished));
    testing::advance(Duration::from_secs(5));
    assert_eq!(app.last_frame(), "crab");
    assert_eq!(*finished.borrow(), ["crab"], "the first search is cancelled");
}

#[test]
fn tasks_of_an_effect_end_with_the_component() {
    let finished = Rc::new(RefCell::new(Vec::new()));
    let app = testing::render(search("crab", &finished));
    testing::settle();
    app.rerender(jsx! { <Text>"gone"</Text> });
    testing::advance(Duration::from_secs(5));
    assert!(finished.borrow().is_empty());
    // Nothing keeps the app alive.
    app.wait_until_exit().unwrap();
}

#[test]
fn cancelling_twice_or_too_late_is_fine() {
    let app = testing::render(jsx! { <Text>"x"</Text> });
    let done = Rc::new(RefCell::new(0));
    let count = Rc::clone(&done);
    let task = spawn(async move { *count.borrow_mut() += 1 });
    testing::settle();
    task.cancel();
    task.cancel();
    assert_eq!(*done.borrow(), 1);
    drop(app);
}
