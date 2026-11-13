use rs_connect_four::game::{BoardSize, Cell, Disc, Game, MoveError, Outcome, Side, column_name, parse_column};

fn game_with(size: BoardSize, moves: &[usize]) -> Game {
    let mut game = Game::new(size, Side::Human);
    for &column in moves {
        game.play(column).unwrap();
    }
    game
}

#[test]
fn board_size_and_column_notation_obey_boundaries() {
    assert!(BoardSize::new(4, 4).is_ok());
    assert!(BoardSize::new(10, 9).is_ok());
    for (cols, rows) in [(3, 6), (11, 6), (7, 3), (7, 10)] {
        assert!(BoardSize::new(cols, rows).is_err(), "{cols}x{rows}");
    }

    for (text, cols, expected) in [
        ("a", 7, Some(0)),
        ("G", 7, Some(6)),
        ("1", 7, Some(0)),
        ("7", 7, Some(6)),
        ("j", 10, Some(9)),
        ("10", 10, Some(9)),
        ("0", 10, None),
        ("11", 10, None),
        ("h", 7, None),
        ("", 7, None),
    ] {
        assert_eq!(parse_column(text, cols), expected, "{text:?}");
    }
    assert_eq!(column_name(0), "a");
    assert_eq!(column_name(9), "j");
    assert_eq!(column_name(10), "?");
}

#[test]
fn first_side_is_red_and_gravity_uses_the_lowest_empty_cell() {
    let size = BoardSize::new(7, 6).unwrap();
    let mut game = Game::new(size, Side::Cpu);
    assert_eq!(game.to_move, Side::Cpu);
    assert_eq!(game.disc_for(Side::Cpu), Disc::Red);
    assert_eq!(game.disc_for(Side::Human), Disc::Yellow);

    game.play(3).unwrap();
    game.play(3).unwrap();
    assert_eq!(game.disc_at(Cell::new(3, 0)), Some(Disc::Red));
    assert_eq!(game.disc_at(Cell::new(3, 1)), Some(Disc::Yellow));
    assert_eq!(game.history, vec![(Side::Cpu, 3), (Side::Human, 3)]);
}

#[test]
fn detects_horizontal_vertical_and_both_diagonal_wins() {
    let size = BoardSize::new(7, 6).unwrap();
    for moves in [
        vec![0, 0, 1, 1, 2, 2, 3],
        vec![0, 1, 0, 1, 0, 1, 0],
        vec![0, 1, 1, 2, 4, 2, 2, 3, 4, 3, 5, 3, 3],
        vec![6, 5, 5, 4, 2, 4, 4, 3, 2, 3, 1, 3, 3],
    ] {
        let game = game_with(size, &moves);
        let Some(Outcome::Win { side, cells }) = game.outcome() else {
            panic!("expected win for {moves:?}");
        };
        assert_eq!(side, Side::Human);
        assert!(cells.len() >= 4);
        assert!(cells.iter().all(|&cell| game.disc_at(cell) == Some(Disc::Red)));
    }
}

#[test]
fn wins_work_at_minimum_and_maximum_board_edges() {
    let minimum = game_with(BoardSize::new(4, 4).unwrap(), &[0, 0, 1, 1, 2, 2, 3]);
    assert!(matches!(minimum.outcome(), Some(Outcome::Win { .. })));

    let maximum = game_with(BoardSize::new(10, 9).unwrap(), &[9, 8, 9, 8, 9, 8, 9]);
    let Some(Outcome::Win { cells, .. }) = maximum.outcome() else {
        panic!("expected edge win");
    };
    assert!(cells.contains(&Cell::new(9, 3)));
}

#[test]
fn detects_a_full_board_draw() {
    let moves = [0, 2, 1, 3, 2, 0, 3, 1, 0, 2, 1, 3, 2, 0, 3, 1];
    let game = game_with(BoardSize::new(4, 4).unwrap(), &moves);
    assert_eq!(game.outcome(), Some(Outcome::Draw));
    assert!(game.legal_moves().is_empty());
}

#[test]
fn play_rejects_out_of_range_full_and_game_over_without_mutation() {
    let size = BoardSize::new(4, 4).unwrap();
    let mut game = Game::new(size, Side::Human);
    assert_eq!(game.play(4), Err(MoveError::OutOfRange));
    assert!(game.history.is_empty());

    for column in [0, 0, 0, 0] {
        game.play(column).unwrap();
    }
    let full = game.clone();
    assert_eq!(game.play(0), Err(MoveError::ColumnFull));
    assert_eq!(game, full);

    let mut won = game_with(size, &[0, 0, 1, 1, 2, 2, 3]);
    let before = won.clone();
    assert_eq!(won.play(3), Err(MoveError::GameOver));
    assert_eq!(won, before);
}

#[test]
fn bitboard_outcome_matches_a_naive_board_for_1000_random_games() {
    let mut random = 0x6a09_e667_f3bc_c909_u64;
    for index in 0..1000 {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        let cols = 4 + (random as usize % 7);
        let rows = 4 + ((random >> 8) as usize % 6);
        let size = BoardSize::new(cols, rows).unwrap();
        let mut game = Game::new(size, Side::Human);
        let mut board = vec![vec![None; cols]; rows];
        let mut red = true;

        while game.outcome().is_none() {
            let legal = game.legal_moves();
            if legal.is_empty() {
                break;
            }
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let column = legal[random as usize % legal.len()];
            let row = board.iter().position(|line| line[column].is_none()).unwrap();
            board[row][column] = Some(if red { Disc::Red } else { Disc::Yellow });
            red = !red;
            game.play(column).unwrap();

            let naive_win = naive_winner(&board);
            match (game.outcome(), naive_win) {
                (Some(Outcome::Win { side, .. }), Some(disc)) => assert_eq!(game.disc_for(side), disc),
                (Some(Outcome::Draw), None) => assert!(board.iter().flatten().all(Option::is_some)),
                (None, None) => {}
                (actual, expected) => panic!("game {index}: actual={actual:?}, expected={expected:?}"),
            }
        }
    }
}

fn naive_winner(board: &[Vec<Option<Disc>>]) -> Option<Disc> {
    let rows = board.len() as isize;
    let cols = board[0].len() as isize;
    for row in 0..rows {
        for col in 0..cols {
            let Some(disc) = board[row as usize][col as usize] else {
                continue;
            };
            for (dc, dr) in [(1_isize, 0_isize), (0, 1), (1, 1), (1, -1)] {
                if (1..4).all(|step| {
                    let x = col + dc * step;
                    let y = row + dr * step;
                    x >= 0 && x < cols && y >= 0 && y < rows && board[y as usize][x as usize] == Some(disc)
                }) {
                    return Some(disc);
                }
            }
        }
    }
    None
}
