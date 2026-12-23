//! Port of Ink's `examples/concurrent-suspense`.

use std::time::Duration;

use ink_tui::prelude::*;

fn fetch_data(name: &'static str, delay: u64) -> Resource<String> {
    Resource::new(async move {
        sleep(Duration::from_millis(delay)).await;
        format!("Data for \"{name}\" (fetched in {delay}ms)")
    })
}

/// Suspends while fetching.
#[component]
fn DataItem(data: Resource<String>) -> Result<Element> {
    let data = data.read()?;
    Ok(jsx! {
        <Box marginLeft={2}>
            <Text color="green">{data}</Text>
        </Box>
    })
}

#[component]
fn Loading(message: String) -> Element {
    jsx! {
        <Box marginLeft={2}>
            <Text color="yellow">{message}</Text>
        </Box>
    }
}

/// Fetches when it is first shown. The part that suspends is a component of its own, because
/// components that suspend before they were shown lose their state.
#[component]
fn Section(title: String, name: &'static str, delay: u64) -> Element {
    let data = use_memo(move || fetch_data(name, delay), (name, delay));
    jsx! {
        <>
            <Text>{title} " data (" {delay} "ms):"</Text>
            <Suspense fallback={<Loading message={format!("Loading {name} data...")} />}>
                <DataItem data={data} />
            </Suspense>
        </>
    }
}

#[component]
pub fn Demo() -> Element {
    let (show_more, set_show_more) = use_state(|| false);

    // Show more after 2 seconds.
    use_effect(
        move || {
            let timer = set_timeout(move || set_show_more.set(true), Duration::from_secs(2));
            move || timer.clear()
        },
        (),
    );

    jsx! {
        <Box flexDirection="column">
            <Text bold underline>"Concurrent Suspense Demo"</Text>
            <Text dimColor>"(With concurrent: true, Suspense re-renders automatically)"</Text>
            <Box marginTop={1} />

            <Section title="Fast" name="fast" delay={200} />
            <Box marginTop={1} />

            <Section title="Medium" name="medium" delay={800} />
            <Box marginTop={1} />

            <Section title="Slow" name="slow" delay={1500} />

            if show_more {
                <Box marginTop={1} />
                <Section title="Dynamically added" name="dynamic" delay={500} />
            }
        </Box>
    }
}

fn main() -> Result {
    let options = RenderOptions { concurrent: true, ..RenderOptions::default() };
    render_with(jsx! { <Demo /> }, options).wait_until_exit()
}
