use std::time::{Duration, Instant};

use rs_connect_four::ai::{Difficulty, Rng, choose};
use rs_connect_four::game::{BoardSize, Game, Side};
use rs_connect_four::i18n::Lang;

fn position(moves: &[usize]) -> Game {
    let mut game = Game::new(BoardSize::default(), Side::Human);
    for &column in moves {
        game.play(column).unwrap();
    }
    game
}

#[test]
fn difficulty_labels_and_cycle_match_the_ui() {
    assert_eq!(Difficulty::Easy.label(Lang::Ja), "やさしい");
    assert_eq!(Difficulty::Normal.label(Lang::En), "Normal");
    assert_eq!(Difficulty::Strong.label(Lang::En), "Strong");
    assert_eq!(Difficulty::Easy.next(), Difficulty::Normal);
    assert_eq!(Difficulty::Normal.next(), Difficulty::Strong);
    assert_eq!(Difficulty::Strong.next(), Difficulty::Easy);
}

#[test]
fn xorshift_operations_stay_inside_their_ranges() {
    let mut rng = Rng::from_seed(0);
    for _ in 0..1000 {
        assert_eq!(rng.range(4, 4), 4);
        assert!((3..=9).contains(&rng.range(3, 9)));
        assert!((0.0..1.0).contains(&rng.unit()));
        assert!(!rng.chance(0));
        assert!(rng.chance(100));
    }
}

#[test]
fn every_difficulty_takes_an_immediate_win() {
    let game = position(&[0, 0, 1, 1, 2, 2]);
    for difficulty in [Difficulty::Easy, Difficulty::Normal, Difficulty::Strong] {
        for seed in 1..=8 {
            assert_eq!(choose(&game, difficulty, &mut Rng::from_seed(seed)), Some(3));
        }
    }
}

#[test]
fn normal_and_strong_always_block_an_immediate_loss() {
    let game = position(&[6, 0, 6, 1, 5, 2]);
    for difficulty in [Difficulty::Normal, Difficulty::Strong] {
        for seed in 1..=8 {
            assert_eq!(choose(&game, difficulty, &mut Rng::from_seed(seed)), Some(3));
        }
    }
}

#[test]
fn all_difficulties_return_only_legal_moves() {
    let game = position(&[0, 0, 0, 0, 1, 1]);
    let legal = game.legal_moves();
    for difficulty in [Difficulty::Easy, Difficulty::Normal, Difficulty::Strong] {
        for seed in 1..=4 {
            let column = choose(&game, difficulty, &mut Rng::from_seed(seed)).unwrap();
            assert!(legal.contains(&column), "{difficulty:?}: {column}");
        }
    }
}

#[test]
fn strong_returns_within_its_budget_plus_margin() {
    let game = position(&[3, 2, 3, 2, 4, 1, 4, 1]);
    let started = Instant::now();
    let column = choose(&game, Difficulty::Strong, &mut Rng::from_seed(7));
    assert!(column.is_some());
    assert!(started.elapsed() <= Duration::from_millis(1_200), "elapsed={:?}", started.elapsed());
}
