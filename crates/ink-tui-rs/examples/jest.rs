//! Port of Ink's `examples/jest`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ink_tui::prelude::*;

const PATHS: [&str; 10] = [
    "tests/login.js",
    "tests/signup.js",
    "tests/forgot-password.js",
    "tests/reset-password.js",
    "tests/view-profile.js",
    "tests/edit-profile.js",
    "tests/delete-profile.js",
    "tests/posts.js",
    "tests/post.js",
    "tests/comments.js",
];
const CONCURRENCY: usize = 4;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Runs,
    Pass,
    Fail,
}

#[derive(Clone, PartialEq)]
struct TestResult {
    path: &'static str,
    status: Status,
}

#[component]
fn Test(status: Status, path: &'static str) -> Element {
    let (label, background) = match status {
        Status::Runs => (" RUNS ", "yellow"),
        Status::Pass => (" PASS ", "green"),
        Status::Fail => (" FAIL ", "red"),
    };
    let (directory, file) = path.split_once('/').unwrap_or(("", path));

    jsx! {
        <Box>
            <Text color="black" backgroundColor={background}>{label}</Text>

            <Box marginLeft={1}>
                <Text dimColor>{directory} "/"</Text>
                <Text bold color="white">{file}</Text>
            </Box>
        </Box>
    }
}

#[component]
fn Summary(is_finished: bool, passed: usize, failed: usize, time: Duration) -> Element {
    jsx! {
        <Box flexDirection="column" marginTop={1}>
            <Box>
                <Box width={14}>
                    <Text bold>"Test Suites:"</Text>
                </Box>
                if failed > 0 {
                    <Text bold color="red">{failed} " failed, "</Text>
                }
                if passed > 0 {
                    <Text bold color="green">{passed} " passed, "</Text>
                }
                <Text>{passed + failed} " total"</Text>
            </Box>

            <Box>
                <Box width={14}>
                    <Text bold>"Time:"</Text>
                </Box>
                <Text>{format!("{:.0?}", time)}</Text>
            </Box>

            if is_finished {
                <Box>
                    <Text dimColor>"Ran all test suites."</Text>
                </Box>
            }
        </Box>
    }
}

async fn run_test(
    path: &'static str,
    set_running: SetState<Vec<TestResult>>,
    set_completed: SetState<Vec<TestResult>>,
) {
    set_running.update(move |mut tests| {
        tests.push(TestResult { path, status: Status::Runs });
        tests
    });

    sleep(Duration::from_millis(fastrand::u64(0..1000))).await;

    let status = if fastrand::bool() { Status::Pass } else { Status::Fail };
    set_running.update(move |mut tests| {
        tests.retain(|test| test.path != path);
        tests
    });
    set_completed.update(move |mut tests| {
        tests.push(TestResult { path, status });
        tests
    });
}

#[component]
pub fn Jest() -> Element {
    let (start_time, _) = use_state(Instant::now);
    let (completed, set_completed) = use_state(Vec::<TestResult>::new);
    let (running, set_running) = use_state(Vec::<TestResult>::new);

    use_effect(
        move || {
            let queue = Rc::new(RefCell::new(VecDeque::from(PATHS)));
            for _ in 0..CONCURRENCY {
                let queue = Rc::clone(&queue);
                let next = move || queue.borrow_mut().pop_front();
                spawn(async move {
                    while let Some(path) = next() {
                        run_test(path, set_running, set_completed).await;
                    }
                });
            }
        },
        (),
    );

    let count = |status| completed.iter().filter(|test| test.status == status).count();
    let (passed, failed) = (count(Status::Pass), count(Status::Fail));

    jsx! {
        <Box flexDirection="column">
            <Static items={completed}>
                {|test: TestResult, _| jsx! { <Test key={test.path} status={test.status} path={test.path} /> }}
            </Static>

            if !running.is_empty() {
                <Box flexDirection="column" marginTop={1}>
                    for test in running {
                        <Test key={test.path} status={test.status} path={test.path} />
                    }
                </Box>
            }

            <Summary
                isFinished={passed + failed == PATHS.len()}
                passed={passed}
                failed={failed}
                time={start_time.elapsed()}
            />
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <Jest /> }).wait_until_exit()
}
