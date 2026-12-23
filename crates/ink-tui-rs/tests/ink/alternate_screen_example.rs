use crate::render_examples::alternate_screen::{
    Action, BOARD_HEIGHT, BOARD_WIDTH, Direction, GameState, Point, game_reducer,
};

fn point((x, y): (i32, i32)) -> Point {
    Point { x, y }
}

#[test]
fn snake_can_move_into_the_tail_cell_when_the_tail_moves_away() {
    let state = GameState {
        snake: [(2, 1), (1, 1), (1, 2), (2, 2)].map(point).into(),
        food: Point { x: 0, y: 0 },
        score: 3,
        is_over: false,
        is_won: false,
        frame: 10,
    };
    let next = game_reducer(state, Action::Tick(Direction::Down));
    assert!(!next.is_over);
    assert_eq!(next.snake, [(2, 2), (2, 1), (1, 1), (1, 2)].map(point));
    assert_eq!(next.score, 3);
}

#[test]
fn snake_ends_with_a_win_when_it_fills_the_board() {
    // Every cell but the first one, in a zigzag.
    let row = |y| (0..BOARD_WIDTH).map(move |x| (if y % 2 == 0 { x } else { BOARD_WIDTH - 1 - x }, y));
    let snake: Vec<Point> = (0..BOARD_HEIGHT).flat_map(row).skip(1).map(point).collect();
    let state = GameState {
        score: snake.len() - 3,
        snake,
        food: Point { x: 0, y: 0 },
        is_over: false,
        is_won: false,
        frame: 42,
    };
    let next = game_reducer(state, Action::Tick(Direction::Left));
    assert!(next.is_over && next.is_won);
    assert_eq!((next.score, next.snake.len()), (297, 300));
}
