//! Port of Ink's `ErrorOverview`: the screen that an app ends with after an error.

use std::fs;
use std::path::Path;

use ink_tui_macros::jsx;

use crate::error::{Error, Origin, Result};
use crate::runtime::{Component, Element};

/// Lines shown before and after the one that failed.
const EXCERPT_LINES: usize = 3;

pub(super) struct ErrorOverview {
    pub error: Error,
}

/// One line of the stack: a function or component, and where it is if that is known.
#[derive(Debug, PartialEq)]
struct Frame {
    name: String,
    origin: Option<Origin>,
}

/// The source around the error. Not available when the app runs on another computer.
fn excerpt(origin: &Origin) -> Vec<(usize, String)> {
    // Paths start at the root of the workspace, which can be above the current directory.
    let directories = std::env::current_dir().unwrap_or_default();
    let source = directories.ancestors().find_map(|dir| fs::read_to_string(dir.join(&origin.file)).ok());
    let Some(source) = source else { return Vec::new() };
    let line = origin.line as usize;
    if line == 0 || line > source.split('\n').count() {
        return Vec::new();
    }
    source
        .split('\n')
        .enumerate()
        .map(|(index, text)| (index + 1, text.trim_end_matches('\r').replace('\t', "  ")))
        .filter(|(number, _)| number.abs_diff(line) <= EXCERPT_LINES)
        .collect()
}

/// Parse the text form of a backtrace, leaving out Rust's own functions and this crate's.
fn parse_backtrace(backtrace: &str) -> Vec<Frame> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut name = None;
    for line in backtrace.lines() {
        let line = line.trim();
        if let Some(place) = line.strip_prefix("at ") {
            let mut parts = place.rsplitn(3, ':');
            let (column, row, file) = (parts.next(), parts.next(), parts.next());
            let origin = match (file, row.and_then(|r| r.parse().ok()), column.and_then(|c| c.parse().ok())) {
                (Some(file), Some(line), Some(column)) => {
                    let file = file.strip_prefix("./").or_else(|| file.strip_prefix(".\\")).unwrap_or(file);
                    Origin { file: file.to_owned(), line, column }
                }
                _ => continue,
            };
            let is_internal = origin.file.contains("/rustc/")
                || origin.file.contains("\\rustc\\")
                || Path::new(&origin.file).starts_with(env!("CARGO_MANIFEST_DIR"));
            if let Some(name) = name.take().filter(|_| !is_internal) {
                frames.push(Frame { name, origin: Some(origin) });
            }
        } else if let Some((_, function)) = line.split_once(": ") {
            name = Some(function.to_owned());
        }
    }
    frames
}

fn stack(error: &Error) -> Vec<Frame> {
    let frames = error.backtrace().map(parse_backtrace).unwrap_or_default();
    if !frames.is_empty() {
        return frames;
    }
    // Without a backtrace, the components around the error are the next best thing.
    let mut origin = error.origin().cloned();
    let components = error.components().iter();
    components.map(|name| Frame { name: (*name).to_owned(), origin: origin.take() }).collect()
}

/// Paths below the current directory are shown relative to it.
fn relative(file: &str) -> String {
    let current = std::env::current_dir().ok();
    let path = Path::new(file);
    current.and_then(|current| path.strip_prefix(current).ok()).unwrap_or(path).display().to_string()
}

impl Component for ErrorOverview {
    fn render(&self) -> Result<Element> {
        let error = &self.error;
        let origin = error.origin().filter(|origin| origin.line > 0);
        let excerpt = origin.map(excerpt).unwrap_or_default();
        let number_width = excerpt.iter().map(|(number, _)| number.to_string().len()).max().unwrap_or(0);
        let failed_line = origin.map_or(0, |origin| origin.line as usize);
        let stack = stack(error);

        Ok(jsx! {
            <Box flexDirection="column" padding={1}>
                <Box>
                    <Text backgroundColor="red" color="white">" ERROR "</Text>
                    <Text>" " {error.to_string()}</Text>
                </Box>

                if let Some(Origin { file, line, column }) = origin {
                    <Box marginTop={1}>
                        <Text dimColor>{format!("{}:{line}:{column}", relative(file))}</Text>
                    </Box>
                }

                if !excerpt.is_empty() {
                    <Box marginTop={1} flexDirection="column">
                        for (number, text) in excerpt {
                            let is_failed = number == failed_line;
                            let color = is_failed.then_some("white");
                            let background = is_failed.then_some("red");
                            <Box key={number}>
                                <Box width={number_width + 1}>
                                    <Text
                                        dimColor={!is_failed}
                                        backgroundColor={background}
                                        color={color}
                                        aria-label={
                                            if is_failed { format!("Line {number}, error") } else { format!("Line {number}") }
                                        }
                                    >
                                        {format!("{number:>number_width$}:")}
                                    </Text>
                                </Box>
                                <Text backgroundColor={background} color={color}>{format!(" {text}")}</Text>
                            </Box>
                        }
                    </Box>
                }

                if !stack.is_empty() {
                    <Box marginTop={1} flexDirection="column">
                        for (index, Frame { name, origin }) in stack.into_iter().enumerate() {
                            <Box key={index}>
                                <Text dimColor>"- "</Text>
                                <Text dimColor bold>{name}</Text>
                                if let Some(Origin { file, line, column }) = origin {
                                    let file = relative(&file);
                                    <Text
                                        dimColor
                                        color="gray"
                                        aria-label={format!("at {file} line {line} column {column}")}
                                    >
                                        {format!(" ({file}:{line}:{column})")}
                                    </Text>
                                }
                            </Box>
                        }
                    </Box>
                }
            </Box>
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_to_string::render_to_string;
    use crate::text::strip::strip_ansi;

    fn show(error: Error) -> String {
        let output = render_to_string(Element::component(ErrorOverview { error }), 100).unwrap();
        strip_ansi(&output).into_owned()
    }

    #[test]
    fn shows_the_message_the_place_and_the_source() {
        let error = Error::new("Oh no"); // Source excerpt marker
        let line = error.origin().unwrap().line;
        let output = show(error);
        assert!(output.contains(" ERROR  Oh no"), "{output}");
        assert!(output.contains(&format!("error_overview.rs:{line}:")), "{output}");
        assert!(output.contains("// Source excerpt marker"), "{output}");
    }

    #[test]
    fn multiline_messages_are_shown_once() {
        // Built in parts, because the source of this test is shown too.
        let lines = ["Validation", "failed\nRequired", "field"].join("/");
        let output = show(Error::new(&*lines));
        assert!(output.contains("Validation/failed\n"), "{output}");
        assert_eq!(output.matches(&["Required", "field"].join("/")).count(), 1, "{output}");
    }

    #[test]
    fn components_make_up_the_stack() {
        let error = Error::new("Oh no");
        error.set_components(vec!["Example", "App"]);
        let output = show(error);
        assert!(output.contains(" - Example ("), "{output}");
        assert!(output.contains(" - App\n"), "{output}");
    }

    #[test]
    fn backtraces_are_parsed_without_internal_frames() {
        let frames = parse_backtrace(
            "   0: std::panicking::begin_panic\n             at /rustc/abc/library/std/src/panicking.rs:689:5\n   \
             1: demo::Example\n             at ./src/main.rs:10:9\n   2: main\n   3: demo::main\n             \
             at C:\\demo\\src\\main.rs:20:1\n",
        );
        let origin = |file: &str, line, column| Some(Origin { file: file.to_owned(), line, column });
        assert_eq!(
            frames,
            [
                Frame { name: "demo::Example".into(), origin: origin("src/main.rs", 10, 9) },
                Frame { name: "demo::main".into(), origin: origin("C:\\demo\\src\\main.rs", 20, 1) },
            ]
        );
    }
}
