use std::time::Duration;

use rs_connect_four::game::{BoardSize, Evaluation, Game, Side};
use rs_connect_four::search::{SearchLimits, best_moves, search};

fn position(cols: usize, rows: usize, moves: &[usize]) -> Game {
    let mut game = Game::new(BoardSize::new(cols, rows).unwrap(), Side::Human);
    for &column in moves {
        game.play(column).unwrap();
    }
    game
}

#[test]
fn empty_four_by_four_is_proved_draw_by_full_search() {
    let game = position(4, 4, &[]);
    let result = search(&game, SearchLimits::unlimited());
    assert!(result.exhaustive, "{result:?}");
    assert!(result.evaluations.iter().flatten().all(|value| *value == Evaluation::Score(0)));
    assert_eq!(best_moves(&result), vec![0, 1, 2, 3]);
}

#[test]
fn empty_five_by_four_and_four_by_five_are_fully_solved() {
    let five_by_four = search(&position(5, 4, &[]), SearchLimits::unlimited());
    assert!(five_by_four.exhaustive);
    assert_eq!(
        five_by_four.evaluations,
        vec![
            Some(Evaluation::Loss(20)),
            Some(Evaluation::Score(0)),
            Some(Evaluation::Score(0)),
            Some(Evaluation::Score(0)),
            Some(Evaluation::Loss(20)),
        ]
    );

    let four_by_five = search(&position(4, 5, &[]), SearchLimits::unlimited());
    assert!(four_by_five.exhaustive);
    assert_eq!(four_by_five.evaluations, vec![Some(Evaluation::Score(0)); 4]);
}

#[test]
fn tactical_search_takes_a_win_and_blocks_an_immediate_loss() {
    let win = position(7, 6, &[0, 0, 1, 1, 2, 2]);
    let result = search(&win, SearchLimits::depth(2));
    assert_eq!(result.evaluations[3], Some(Evaluation::Win(1)));
    assert_eq!(best_moves(&result), vec![3]);

    let block = position(7, 6, &[6, 0, 6, 1, 5, 2]);
    let result = search(&block, SearchLimits::depth(2));
    assert_eq!(best_moves(&result), vec![3]);
}

#[test]
fn tactical_search_finds_a_two_ply_double_threat() {
    let game = position(7, 6, &[2, 5, 1, 3, 5, 4, 3, 1, 3, 4, 2, 0, 6, 1]);
    let result = search(&game, SearchLimits::depth(3));
    assert_eq!(result.evaluations[3], Some(Evaluation::Win(3)));
    assert_eq!(result.evaluations[4], Some(Evaluation::Win(3)));
    assert_eq!(best_moves(&result), vec![3, 4]);
}

#[test]
fn a_depth_cutoff_never_claims_a_heuristic_as_a_proved_win() {
    let game = position(7, 6, &[]);
    let result = search(&game, SearchLimits::depth(1));
    assert!(result.evaluations.iter().flatten().all(|value| matches!(value, Evaluation::Score(_))));
    assert!(!result.exhaustive);
}

#[test]
fn timed_search_returns_a_complete_legal_root_layer() {
    let game = position(10, 9, &[]);
    let result = search(
        &game,
        SearchLimits {
            max_depth: None,
            time_limit: Some(Duration::from_millis(30)),
        },
    );
    assert!(result.completed_depth >= 1);
    assert_eq!(result.evaluations.iter().flatten().count(), game.legal_moves().len());
}

#[test]
fn best_moves_prefer_fast_wins_and_slow_losses_then_scores() {
    use rs_connect_four::search::SearchResult;

    let result = SearchResult {
        evaluations: vec![Some(Evaluation::Win(5)), Some(Evaluation::Win(3)), Some(Evaluation::Win(3))],
        completed_depth: 1,
        exhaustive: false,
    };
    assert_eq!(best_moves(&result), vec![1, 2]);

    let result = SearchResult {
        evaluations: vec![Some(Evaluation::Loss(2)), Some(Evaluation::Loss(7))],
        completed_depth: 1,
        exhaustive: true,
    };
    assert_eq!(best_moves(&result), vec![1]);

    let result = SearchResult {
        evaluations: vec![Some(Evaluation::Score(-3)), Some(Evaluation::Score(12)), None],
        completed_depth: 1,
        exhaustive: false,
    };
    assert_eq!(best_moves(&result), vec![1]);
}

#[test]
fn exhaustive_search_matches_naive_minimax_on_small_board_samples() {
    let draw_4x4 = [0, 2, 1, 3, 2, 0, 3, 1, 0, 2, 1, 3, 2, 0, 3, 1];
    let draw_5x4 = [0, 2, 1, 3, 4, 0, 2, 1, 3, 4, 0, 2, 1, 3, 4, 0, 2, 1, 3, 4];
    let samples = [
        position(4, 4, &draw_4x4[..8]),
        position(4, 4, &draw_4x4[..10]),
        position(4, 4, &draw_4x4[..12]),
        position(5, 4, &draw_5x4[..12]),
        position(5, 4, &draw_5x4[..14]),
        position(5, 4, &draw_5x4[..16]),
        position(4, 5, &draw_4x4[..12]),
        position(4, 5, &draw_4x4[..14]),
        position(4, 5, &draw_4x4),
    ];
    for game in samples {
        assert!(game.outcome().is_none(), "{game:?}");
        let result = search(&game, SearchLimits::unlimited());
        assert!(result.exhaustive, "{game:?}: {result:?}");
        for column in game.legal_moves() {
            assert_eq!(
                result.evaluations[column],
                Some(naive_move_value(&game, column)),
                "{game:?}, col={column}"
            );
        }
    }
}

fn naive_move_value(game: &Game, column: usize) -> Evaluation {
    let mover = game.to_move;
    let mut child = game.clone();
    child.play(column).unwrap();
    match child.outcome() {
        Some(rs_connect_four::game::Outcome::Win { side, .. }) => {
            assert_eq!(side, mover);
            Evaluation::Win(1)
        }
        Some(rs_connect_four::game::Outcome::Draw) => Evaluation::Score(0),
        None => invert(naive_position_value(&child)),
    }
}

fn naive_position_value(game: &Game) -> Evaluation {
    game.legal_moves()
        .into_iter()
        .map(|column| naive_move_value(game, column))
        .reduce(|current, candidate| if naive_better(candidate, current) { candidate } else { current })
        .expect("called only for a non-terminal position")
}

fn invert(value: Evaluation) -> Evaluation {
    match value {
        Evaluation::Win(turns) => Evaluation::Loss(turns + 1),
        Evaluation::Loss(turns) => Evaluation::Win(turns + 1),
        Evaluation::Score(0) => Evaluation::Score(0),
        other => panic!("full minimax returned {other:?}"),
    }
}

fn naive_better(candidate: Evaluation, current: Evaluation) -> bool {
    match (candidate, current) {
        (Evaluation::Win(a), Evaluation::Win(b)) => a < b,
        (Evaluation::Win(_), _) => true,
        (_, Evaluation::Win(_)) => false,
        (Evaluation::Score(_), Evaluation::Loss(_)) => true,
        (Evaluation::Loss(_), Evaluation::Score(_)) => false,
        (Evaluation::Score(_), Evaluation::Score(_)) => false,
        (Evaluation::Loss(a), Evaluation::Loss(b)) => a > b,
        (Evaluation::Unknown, _) | (_, Evaluation::Unknown) => panic!("naive minimax never returns unknown"),
    }
}
