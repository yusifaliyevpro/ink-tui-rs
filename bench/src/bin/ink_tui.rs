//! The same screen as in `ink.mjs` and `iocraft.rs`.

use std::cell::Cell;
use std::hint::black_box;
use std::io;
use std::rc::Rc;
use std::time::Instant;

use ink_tui::prelude::*;
use ink_tui::{OutputStream, testing::TestStdin};

const ROWS: usize = 40;

#[component]
fn Row(index: usize, is_selected: bool) -> Element {
    jsx! {
        <Box gap={2}>
            <Text color="greenBright">{if is_selected { "❯" } else { " " }}</Text>
            <Box width={28}>
                <Text bold={is_selected} color={if is_selected { "whiteBright" } else { "white" }}>"package-" {index}</Text>
            </Box>
            <Box width={14}><Text color="red">"1.0." {index}</Text></Box>
            <Box width={14}><Text color="greenBright">"2.0." {index}</Text></Box>
        </Box>
    }
}

#[component]
fn Screen(selected: usize) -> Element {
    jsx! {
        <Box flexDirection="column" borderStyle="round" borderColor="gray" paddingX={1}>
            for index in 0..ROWS { <Row key={index} index={index} isSelected={index == selected} /> }
        </Box>
    }
}

/// A terminal that throws everything away.
#[derive(Default)]
struct Nowhere {
    frames: Cell<usize>,
}

impl OutputStream for Nowhere {
    fn write(&self, data: &str) -> io::Result<()> {
        self.frames.set(self.frames.get() + usize::from(black_box(data).len() > 20));
        Ok(())
    }

    fn is_tty(&self) -> bool {
        true
    }

    fn columns(&self) -> Option<usize> {
        Some(100)
    }

    fn rows(&self) -> Option<usize> {
        Some(60)
    }
}

fn measure(name: &str, times: u32, mut run: impl FnMut(usize)) {
    (0..times as usize / 5).for_each(&mut run);
    let start = Instant::now();
    (0..times as usize).for_each(&mut run);
    println!("{name}: {:.1} µs", start.elapsed().as_secs_f64() * 1e6 / f64::from(times));
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("print") {
        println!("{}", render_to_string(jsx! { <Screen selected={3} /> }, 100).unwrap());
        return;
    }
    ink_tui::set_color_level(ink_tui::ColorLevel::TrueColor);
    measure("render to string", 2000, |index| {
        black_box(render_to_string(jsx! { <Screen selected={index % ROWS} /> }, 100).unwrap());
    });
    for incremental_rendering in [false, true] {
        let stdout = Rc::new(Nowhere::default());
        let options = RenderOptions {
            stdout: Some(stdout.clone()),
            stdin: Some(TestStdin::new()),
            interactive: Some(true),
            max_fps: 0,
            incremental_rendering,
            ..RenderOptions::default()
        };
        let app = render_with(jsx! { <Screen selected={0} /> }, options);
        let name = if incremental_rendering { "update, incremental" } else { "update" };
        measure(name, 5000, |index| app.rerender(jsx! { <Screen selected={index % ROWS} /> }));
        assert!(stdout.frames.get() >= 6000, "every update is drawn");
    }
}
