//! 結果画面の «評価の推移の帯»（推定）と悪手の判定．
//!
//! 帯の値は CPU と同じ探索（`search::search`）を深さ固定（`ESTIMATE_DEPTH`）・時間制限なしで呼んだ結果なので，
//! テストでも同じ探索を手ごとに呼んで照らし合わせる．

use std::path::PathBuf;

use rs_connect_four::analysis::{
    AHEAD_SCORE, BLUNDER_DROP, ESTIMATE_DEPTH, Standing, TrailPoint, blunder_counts, evaluation_trail, flip, from_perspective, is_blunder,
    position_value, standing,
};
use rs_connect_four::game::{BoardSize, Evaluation, Game, Outcome, Side};
use rs_connect_four::record::{Record, parse};
use rs_connect_four::search::{SearchLimits, best_moves, search};

const RECORDS: [&str; 3] = ["small-board.c4rec", "standard-red-wins.c4rec", "unfinished.c4rec"];

fn record(name: &str) -> Record {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
    parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn trail(record: &Record, perspective: Side) -> Vec<TrailPoint> {
    evaluation_trail(record.size, record.first, &record.moves, perspective, ESTIMATE_DEPTH)
}

/// 帯の値をテストの側で求め直す: 終局していれば実際の勝敗，そうでなければ探索の最善の列の値を，表示する側の視点に直す．
fn expected_value(game: &Game, perspective: Side) -> Evaluation {
    let for_to_move = match game.outcome() {
        Some(Outcome::Win { side, .. }) => {
            assert_ne!(side, game.to_move, "the side that just moved is the winner");
            Evaluation::Loss(0)
        }
        Some(Outcome::Draw) => Evaluation::Score(0),
        None => {
            let result = search(game, SearchLimits::depth(ESTIMATE_DEPTH));
            let best = best_moves(&result);
            result.evaluations[best[0]].unwrap()
        }
    };
    if game.to_move == perspective { for_to_move } else { flip(for_to_move) }
}

#[test]
fn trail_points_match_a_fixed_depth_search_per_move_from_both_sides() {
    for name in RECORDS {
        let record = record(name);
        for perspective in [Side::Human, Side::Cpu] {
            let points = trail(&record, perspective);
            assert_eq!(points.len(), record.moves.len(), "{name}");
            let mut game = Game::new(record.size, record.first);
            for (index, (&column, point)) in record.moves.iter().zip(&points).enumerate() {
                let mover = game.to_move;
                game.play(column).unwrap();
                assert_eq!(point.mover, mover, "{name} move {}", index + 1);
                assert_eq!(point.column, column, "{name} move {}", index + 1);
                assert_eq!(
                    point.value,
                    expected_value(&game, perspective),
                    "{name} {perspective:?} move {}",
                    index + 1
                );
                assert_eq!(point.standing, standing(point.value), "{name} move {}", index + 1);
            }
        }
    }
}

#[test]
fn both_sides_see_mirrored_values() {
    for name in RECORDS {
        let record = record(name);
        let human = trail(&record, Side::Human);
        let cpu = trail(&record, Side::Cpu);
        for (h, c) in human.iter().zip(&cpu) {
            assert_eq!(h.value, flip(c.value), "{name}");
            assert_eq!(h.blunder, c.blunder, "the blunder does not depend on who is watching: {name}");
        }
    }
}

#[test]
fn a_finished_record_ends_on_the_real_result() {
    // standard-red-wins: Alice（人間側・先手・赤）が 15 手目で勝つ．
    let record = record("standard-red-wins.c4rec");
    let game = record.game_at(record.moves.len()).unwrap();
    assert!(matches!(game.outcome(), Some(Outcome::Win { side: Side::Human, .. })));
    assert_eq!(trail(&record, Side::Human).last().unwrap().value, Evaluation::Win(0));
    assert_eq!(trail(&record, Side::Cpu).last().unwrap().value, Evaluation::Loss(0));
    assert_eq!(trail(&record, Side::Human).last().unwrap().standing, Standing::Ahead);
    assert_eq!(trail(&record, Side::Cpu).last().unwrap().standing, Standing::Behind);

    // 引き分けで終わった局面は互角．
    let size = BoardSize::new(4, 4).unwrap();
    let draw = [0, 2, 1, 3, 2, 0, 3, 1, 0, 2, 1, 3, 2, 0, 3, 1];
    let mut game = Game::new(size, Side::Human);
    for column in draw {
        game.play(column).unwrap();
    }
    assert_eq!(game.outcome(), Some(Outcome::Draw));
    for perspective in [Side::Human, Side::Cpu] {
        let last = *evaluation_trail(size, Side::Human, &draw, perspective, ESTIMATE_DEPTH).last().unwrap();
        assert_eq!(last.value, Evaluation::Score(0));
        assert_eq!(last.standing, Standing::Even);
    }
}

/// 棋譜の名前，先手から見た段階，悪手の手（1 始まり），側ごとの悪手の数（人間側・CPU 側）．
type RecordCase = (&'static str, Vec<Standing>, Vec<usize>, (usize, usize));

#[test]
fn standings_and_blunders_of_every_record_are_fixed() {
    use Standing::{Ahead, Even};
    // 先手の側から見た段階と，悪手の手（1 始まり）．閾値を変えたらここが変わる（docs/development.md の根拠も直す）．
    let cases: [RecordCase; 3] = [
        ("small-board.c4rec", vec![Even; 5], vec![], (0, 0)),
        (
            "standard-red-wins.c4rec",
            [vec![Even; 9], vec![Ahead; 6]].concat(),
            // 10 手目 Bob f（この後に赤が勝ちにつながる脅威を作る）と 12 手目 Bob f（読み切りの負けに落ちた）．
            vec![10, 12],
            (0, 2),
        ),
        ("unfinished.c4rec", vec![Even; 4], vec![], (0, 0)),
    ];
    for (name, standings, blunders, (human, cpu)) in cases {
        let record = record(name);
        let points = trail(&record, record.first);
        assert_eq!(points.iter().map(|point| point.standing).collect::<Vec<_>>(), standings, "{name}");
        let actual = points
            .iter()
            .enumerate()
            .filter(|(_, point)| point.blunder)
            .map(|(index, _)| index + 1)
            .collect::<Vec<_>>();
        assert_eq!(actual, blunders, "{name}");
        let counts = blunder_counts(&points);
        assert_eq!((counts.human, counts.cpu), (human, cpu), "{name}");
    }
}

#[test]
fn values_of_the_standard_record_are_fixed() {
    // docs/development.md の根拠と同じ値．先手（Alice）の側から見た値．
    let record = record("standard-red-wins.c4rec");
    let values = trail(&record, Side::Human).iter().map(|point| point.value).collect::<Vec<_>>();
    let score = Evaluation::Score;
    assert_eq!(
        values,
        [
            score(55),
            score(10),
            score(55),
            score(6),
            score(81),
            score(28),
            score(45),
            score(20),
            score(87),
            score(208),
            score(309),
            Evaluation::Win(3),
            Evaluation::Win(2),
            Evaluation::Win(1),
            Evaluation::Win(0),
        ]
    );
}

#[test]
fn the_side_to_move_with_a_winning_drop_is_ahead_and_the_other_side_behind() {
    // 人間（先手・赤）が a に 3 つ積み，CPU が b に 3 つ．人間の手番で a に置けば勝てる．
    let size = BoardSize::default();
    let mut game = Game::new(size, Side::Human);
    for column in [0, 1, 0, 1, 0, 1] {
        game.play(column).unwrap();
    }
    assert_eq!(game.to_move, Side::Human);
    let value = position_value(&game, ESTIMATE_DEPTH);
    assert_eq!(value, Evaluation::Win(1), "the side to move wins with its next drop");
    assert_eq!(from_perspective(value, game.to_move, Side::Human), Evaluation::Win(1));
    assert_eq!(from_perspective(value, game.to_move, Side::Cpu), Evaluation::Loss(1));

    let human = evaluation_trail(size, Side::Human, &[0, 1, 0, 1, 0, 1], Side::Human, ESTIMATE_DEPTH);
    let cpu = evaluation_trail(size, Side::Human, &[0, 1, 0, 1, 0, 1], Side::Cpu, ESTIMATE_DEPTH);
    assert_eq!(human.last().unwrap().standing, Standing::Ahead);
    assert_eq!(cpu.last().unwrap().standing, Standing::Behind);
    // CPU の 6 手目 b は，a を止めずに勝ちを渡した悪手．
    assert!(human.last().unwrap().blunder);
    assert_eq!(human.last().unwrap().mover, Side::Cpu);

    // CPU が先手でも同じ（先手は赤．表示する側は手番の側に合わせて直す）．
    let mut game = Game::new(size, Side::Cpu);
    for column in [0, 1, 0, 1, 0, 1] {
        game.play(column).unwrap();
    }
    let value = position_value(&game, ESTIMATE_DEPTH);
    assert_eq!(value, Evaluation::Win(1));
    assert_eq!(from_perspective(value, Side::Cpu, Side::Cpu), Evaluation::Win(1));
    assert_eq!(from_perspective(value, Side::Cpu, Side::Human), Evaluation::Loss(1));
}

#[test]
fn a_finished_position_uses_the_outcome_not_the_search() {
    let size = BoardSize::default();
    let mut game = Game::new(size, Side::Human);
    for column in [0, 1, 0, 1, 0, 1, 0] {
        game.play(column).unwrap();
    }
    assert!(game.is_over());
    // 手番は CPU で，人間が勝っている．
    assert_eq!(position_value(&game, ESTIMATE_DEPTH), Evaluation::Loss(0));
}

#[test]
fn handing_over_a_win_is_a_blunder_but_moving_in_a_lost_position_is_not() {
    let (win, loss, score) = (Evaluation::Win, Evaluation::Loss, Evaluation::Score);
    // 勝ちの局面から負けを渡す．
    assert!(is_blunder(win(1), loss(1)));
    // 勝ちから互角への転落．
    assert!(is_blunder(win(3), score(0)));
    assert!(is_blunder(win(3), score(AHEAD_SCORE - 1)));
    // 勝ちを逃しても優勢は保った．
    assert!(!is_blunder(win(3), score(AHEAD_SCORE)));
    assert!(!is_blunder(win(3), win(2)));
    // 既に負けの局面から指す手は悪手にしない．
    assert!(!is_blunder(loss(2), loss(1)));
    assert!(!is_blunder(loss(2), score(-500)));
    // 読み切りの負けに落ちた．
    assert!(is_blunder(score(40), loss(3)));
    assert!(is_blunder(score(-600), loss(3)));
    assert!(!is_blunder(score(-600), win(5)));
    // ヒューリスティック値は下がり幅で判定する．
    assert!(is_blunder(score(50), score(50 - BLUNDER_DROP)));
    assert!(!is_blunder(score(50), score(50 - BLUNDER_DROP + 1)));
    assert!(!is_blunder(score(-50), score(300)));

    // 実際の対局: 勝ちを渡す手と，読み切りの負けの局面からの手．
    let size = BoardSize::default();
    let moves = [0, 6, 0, 6, 0, 6, 1, 6];
    let points = evaluation_trail(size, Side::Human, &moves, Side::Human, ESTIMATE_DEPTH);
    // 6 手目 CPU g は a を止めない悪手，7 手目 人間 b は a での勝ちを逃して g で負ける悪手．
    assert_eq!(
        points.iter().map(|point| point.blunder).collect::<Vec<_>>(),
        [false, false, false, false, false, true, true, false]
    );
    let standard = record("standard-red-wins.c4rec");
    let points = trail(&standard, Side::Human);
    // 14 手目 Bob d は読み切りの負け（Loss 2）からの手なので悪手にしない．
    assert_eq!(points[12].value, Evaluation::Win(2));
    assert!(!points[13].blunder);
}

#[test]
fn standing_uses_the_ahead_threshold_symmetrically() {
    assert_eq!(standing(Evaluation::Score(AHEAD_SCORE)), Standing::Ahead);
    assert_eq!(standing(Evaluation::Score(AHEAD_SCORE - 1)), Standing::Even);
    assert_eq!(standing(Evaluation::Score(0)), Standing::Even);
    assert_eq!(standing(Evaluation::Score(-AHEAD_SCORE + 1)), Standing::Even);
    assert_eq!(standing(Evaluation::Score(-AHEAD_SCORE)), Standing::Behind);
    assert_eq!(standing(Evaluation::Win(9)), Standing::Ahead);
    assert_eq!(standing(Evaluation::Loss(9)), Standing::Behind);
}

/// 深さ・閾値を選んだときの値（各棋譜の評価の列）を書き出す．`--ignored --nocapture` で見る．
#[test]
#[ignore = "prints the evaluation table used to choose the thresholds"]
fn print_evaluation_table() {
    println!("ESTIMATE_DEPTH = {ESTIMATE_DEPTH}, AHEAD_SCORE = {AHEAD_SCORE}, BLUNDER_DROP = {BLUNDER_DROP}");
    for name in RECORDS {
        let record = record(name);
        println!("{name} (first = {:?}, seen from the first player)", record.first);
        let mut game = Game::new(record.size, record.first);
        let mut before = position_value(&game, ESTIMATE_DEPTH);
        for (index, (&column, point)) in record.moves.iter().zip(trail(&record, record.first)).enumerate() {
            let mover = game.to_move;
            game.play(column).unwrap();
            let after = position_value(&game, ESTIMATE_DEPTH);
            println!(
                "  {:>2} {mover:?} {} value {:?} {:?} | mover before {before:?} after {:?}{}",
                index + 1,
                rs_connect_four::game::column_name(column),
                point.value,
                point.standing,
                flip(after),
                if point.blunder { "  BLUNDER" } else { "" }
            );
            before = after;
        }
    }
}
