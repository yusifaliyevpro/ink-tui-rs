//! Port of Ink's `examples/use-animation`.

use std::time::Duration;

use ink_tui::prelude::*;

const RAINBOW: [Color; 6] =
    [Color::Red, Color::Yellow, Color::Green, Color::Cyan, Color::Blue, Color::Magenta];
const SPARKLES: [&str; 4] = ["✦", "✧", "·", "⋆"];
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const TRAIL: usize = RAINBOW.len() * 3;
const TRACK: usize = 44;
const TITLE: &str = "Unicorns are magical!";

/// The unicorn with its trail behind it, as parts of the same color.
fn draw_track(movement: usize) -> Vec<(String, Option<Color>)> {
    let position = movement % TRACK;
    let mut segments: Vec<(String, Option<Color>)> = Vec::new();
    for column in 0..TRACK {
        let distance = (position + TRACK - column) % TRACK;
        let (text, color) = match distance {
            0 => ("🦄", None),
            1..=TRAIL => ("━", Some(RAINBOW[RAINBOW.len() - 1 - (distance - 1) / 3])),
            _ => (" ", None),
        };
        match segments.last_mut() {
            Some(last) if last.1 == color => last.0.push_str(text),
            _ => segments.push((text.to_owned(), color)),
        }
    }
    segments
}

fn draw_sparkles(frame: usize, seed: usize) -> String {
    let sparkle = |index| {
        if (index * 7 + seed * 13) % 19 < 3 { SPARKLES[(frame + index + seed) % SPARKLES.len()] } else { " " }
    };
    (0..TRACK + 4).map(sparkle).collect()
}

#[component]
pub fn UseAnimationDemo() -> Element {
    let (paused, set_paused) = use_state(|| false);

    // Three animations at different speeds.
    let use_frame = |interval| {
        let options = AnimationOptions { interval: Duration::from_millis(interval), is_active: !paused };
        use_animation_with(options).frame
    };
    let current = [use_frame(80), use_frame(50), use_frame(400)];

    // The animations start over when they are resumed, so keep showing the last frame until then.
    let frozen = use_ref([0; 3]);
    if !paused {
        frozen.set(current);
    }
    let [fast, movement, slow] = frozen.current();

    use_input(move |input, _| {
        if input == " " {
            set_paused.update(|paused| !paused);
        }
    });

    jsx! {
        <Box flexDirection="column" padding={1}>
            <Text bold>
                "  "
                for (index, character) in TITLE.chars().enumerate() {
                    <Text key={index} color={RAINBOW[(fast + index) % RAINBOW.len()]}>{character.to_string()}</Text>
                }
            </Text>
            <Text />
            <Text>"  " {draw_sparkles(slow, 0)}</Text>
            <Text>
                "  "
                for (index, (text, color)) in draw_track(movement).into_iter().enumerate() {
                    <Text key={index} color={color}>{text}</Text>
                }
            </Text>
            <Text>"  " {draw_sparkles(slow, 5)}</Text>
            <Text />
            <Text color="cyan">"  " {SPINNER[fast % SPINNER.len()]} " Loading more unicorns..."</Text>
            <Text />
            <Text dimColor>"  Press <space> to " {if paused { "resume" } else { "pause" }}</Text>
        </Box>
    }
}

fn main() -> Result {
    render(jsx! { <UseAnimationDemo /> }).wait_until_exit()
}
