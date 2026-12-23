//! Port of Ink's `examples/alternate-screen`: a snake game.

use std::time::Duration;

use ink_tui::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, PartialEq)]
pub struct GameState {
    pub snake: Vec<Point>,
    pub food: Point,
    pub score: usize,
    pub is_over: bool,
    pub is_won: bool,
    pub frame: usize,
}

#[derive(Clone, Copy)]
pub enum Action {
    Tick(Direction),
    Restart,
}

const HEAD: &str = "🦄";
const BODY: &str = "✨";
const FOOD: &str = "🌈";
const EMPTY: &str = "  ";
const TICK: Duration = Duration::from_millis(150);

pub const BOARD_WIDTH: i32 = 20;
pub const BOARD_HEIGHT: i32 = 15;
const BOARD_COLUMNS: usize = BOARD_WIDTH as usize * 2 + 2;

const RAINBOW: [&str; 7] = ["red", "#FF7F00", "yellow", "green", "cyan", "blue", "magenta"];

fn random_position(exclude: &[Point]) -> Point {
    loop {
        let point = Point { x: fastrand::i32(0..BOARD_WIDTH), y: fastrand::i32(0..BOARD_HEIGHT) };
        if !exclude.contains(&point) {
            return point;
        }
    }
}

fn initial_state() -> GameState {
    let snake: Vec<Point> = [10, 9, 8].map(|x| Point { x, y: 7 }).into();
    let food = random_position(&snake);
    GameState { snake, food, score: 0, is_over: false, is_won: false, frame: 0 }
}

pub fn game_reducer(state: GameState, action: Action) -> GameState {
    let direction = match action {
        Action::Restart => return initial_state(),
        Action::Tick(_) if state.is_over => return state,
        Action::Tick(direction) => direction,
    };

    let mut head = state.snake[0];
    match direction {
        Direction::Up => head.y -= 1,
        Direction::Down => head.y += 1,
        Direction::Left => head.x -= 1,
        Direction::Right => head.x += 1,
    }

    let did_hit_wall = !(0..BOARD_WIDTH).contains(&head.x) || !(0..BOARD_HEIGHT).contains(&head.y);
    let did_eat = head == state.food;
    // The last segment moves away, unless the snake grows.
    let obstacles = if did_eat { &state.snake[..] } else { &state.snake[..state.snake.len() - 1] };
    if did_hit_wall || obstacles.contains(&head) {
        return GameState { is_over: true, is_won: false, ..state };
    }

    let snake: Vec<Point> = std::iter::once(head).chain(obstacles.iter().copied()).collect();
    let is_won = did_eat && snake.len() == (BOARD_WIDTH * BOARD_HEIGHT) as usize;
    GameState {
        food: if did_eat && !is_won { random_position(&snake) } else { state.food },
        score: state.score + usize::from(did_eat),
        is_over: is_won,
        is_won,
        frame: state.frame + 1,
        snake,
    }
}

fn build_board(game: &GameState) -> String {
    let line = "─".repeat(BOARD_WIDTH as usize * 2);
    let mut rows = vec![format!("┌{line}┐")];
    for y in 0..BOARD_HEIGHT {
        let cells = (0..BOARD_WIDTH).map(|x| {
            let point = Point { x, y };
            match game.snake.iter().position(|segment| *segment == point) {
                Some(0) => HEAD,
                Some(_) => BODY,
                None if point == game.food => FOOD,
                None => EMPTY,
            }
        });
        rows.push(format!("│{}│", cells.collect::<String>()));
    }
    rows.push(format!("└{line}┘"));
    rows.join("\n")
}

#[component]
pub fn SnakeGame() -> Element {
    let app = use_app();
    let columns = use_window_size().columns;
    let (game, dispatch) = use_reducer(game_reducer, initial_state);
    let direction = use_ref(Direction::Right);

    use_effect(
        move || {
            let timer = set_interval(move || dispatch.dispatch(Action::Tick(direction.current())), TICK);
            move || timer.clear()
        },
        (),
    );

    let (is_over, head, neck) = (game.is_over, game.snake[0], game.snake[1]);
    use_input(move |input, key| {
        if input == "q" {
            app.exit();
        }

        if is_over {
            if input == "r" {
                direction.set(Direction::Right);
                dispatch.dispatch(Action::Restart);
            }
            return;
        }

        if key.up_arrow && head.y <= neck.y {
            direction.set(Direction::Up);
        } else if key.down_arrow && head.y >= neck.y {
            direction.set(Direction::Down);
        } else if key.left_arrow && head.x <= neck.x {
            direction.set(Direction::Left);
        } else if key.right_arrow && head.x >= neck.x {
            direction.set(Direction::Right);
        }
    });

    let title_color = RAINBOW[game.frame % RAINBOW.len()];
    let margin_left = columns.saturating_sub(BOARD_COLUMNS) / 2;

    jsx! {
        <Box flexDirection="column" paddingY={1}>
            <Box justifyContent="center">
                <Text bold color={title_color}>"🦄 Unicorn Snake 🦄"</Text>
            </Box>

            <Box justifyContent="center" marginTop={1}>
                <Text bold color="yellow">"Score: " {game.score}</Text>
            </Box>

            <Box marginLeft={margin_left} marginTop={1}>
                <Text>{build_board(&game)}</Text>
            </Box>

            if game.is_over {
                <Box justifyContent="center" marginTop={1}>
                    <Text bold color="red">{if game.is_won { "You Win!" } else { "Game Over!" }} " "</Text>
                    <Text dimColor>"r: restart | q: quit"</Text>
                </Box>
            } else {
                <Box justifyContent="center" marginTop={1}>
                    <Text dimColor>"Arrow keys: move | Eat " {FOOD} " to grow | q: quit"</Text>
                </Box>
            }
        </Box>
    }
}

fn main() -> Result {
    let options = RenderOptions { alternate_screen: true, ..RenderOptions::default() };
    render_with(jsx! { <SnakeGame /> }, options).wait_until_exit()
}
