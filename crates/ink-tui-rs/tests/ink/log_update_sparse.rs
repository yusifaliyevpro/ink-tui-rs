use crate::screen::Screen;

#[test]
fn the_screen_reducer_preserves_skipped_cells_until_they_are_erased() {
    let lines = |output: &str| Screen::new(2).write(output).lines();
    assert_eq!(lines("aaaaa\rb\x1b[3CX"), ["baaaX"]);
    for forward in ["\x1b[C", "\x1b[0C", "\x1b[1C"] {
        assert_eq!(lines(&format!("a{forward}b")), ["a b"]);
    }
}
