//! 画像対応の前に記録した文字の画面（`tests/all/ui_baseline/`）との突き合わせ．
//! 終局（`game_over`）とリプレイ（`replay`）の基準は，結果の枠を右の列全体に広げ，リプレイの操作の行を
//! `g/G`・`t タイトル` にしたとき（MYTASK-3698）に作り直した．
//!
//! アニメーション・紙吹雪・探索は時刻と乱数に依存するので，局面は手を直接適用して作り，
//! 列ごとの評価は固定の値を与える．

use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Line;
use rs_connect_four::app::{Analysis, App, Screen};
use rs_connect_four::build_info::short_version;
use rs_connect_four::game::{BoardSize, Evaluation, Side};
use rs_connect_four::i18n::{Lang, Msg};
use rs_connect_four::record::Record;
use rs_connect_four::search::SearchResult;

use super::ui::render_at;

/// 基準の画面の大きさ（rs-nim にそろえた 90×26．既定の 7×6 盤が要るのは 72×24）．
const BASELINE_WIDTH: u16 = 90;
const BASELINE_HEIGHT: u16 = 26;

fn played(lang: Lang, first: Side, moves: &[usize]) -> App {
    let mut app = App::new().with_lang(lang);
    app.first = first;
    app.start();
    for &column in moves {
        let side = app.game.to_move;
        let disc = app.game.disc_for(side);
        app.game.play(column).unwrap();
        app.log.push((side, disc, column));
        app.cursor = column;
    }
    app
}

fn replay_record() -> Record {
    Record {
        size: BoardSize::default(),
        first: Side::Human,
        names: [Some("Alice".into()), Some("Bob".into())],
        moves: vec![3, 3, 2, 4, 4, 2, 1],
    }
}

/// 基準の 4 画面（タイトル・対局中・終局・リプレイの途中）．
fn baseline_screens(lang: Lang) -> [(&'static str, App); 4] {
    let title = App::new().with_lang(lang);

    // 対局中: 4 手進めて人の手番．列ごとの評価を表示する．
    let mut playing = played(lang, Side::Human, &[3, 3, 2, 4]);
    playing.message = Msg::HumanTurn.text(lang).into();
    playing.show_evaluation = true;
    playing.analysis = Analysis::Ready(SearchResult {
        evaluations: vec![
            Some(Evaluation::Score(-2)),
            Some(Evaluation::Win(5)),
            Some(Evaluation::Score(1)),
            Some(Evaluation::Score(0)),
            Some(Evaluation::Loss(4)),
            Some(Evaluation::Unknown),
            Some(Evaluation::Score(-1)),
        ],
        completed_depth: 8,
        exhaustive: false,
    });

    // 終局: 人が縦に 4 つ並べて勝った直後．
    let mut game_over = played(lang, Side::Human, &[0, 1, 0, 1, 0, 1, 0]);
    assert!(game_over.game.is_over());
    game_over.screen = Screen::GameOver;
    game_over.message = Msg::HumanWins.text(lang).into();
    game_over.stats.wins = 1;
    // 結果の枠の推定の帯（別スレッドを使わずにこの場で求める）．
    game_over.compute_result_trail_now();

    // リプレイ: `→` は落下のアニメーション（実時間）を始めるので，`End` と `←` で途中の局面へ移る．
    let mut replay = App::new_replay(replay_record(), Duration::from_millis(1_500), true, false, lang);
    replay.on_key(KeyEvent::from(KeyCode::End));
    replay.on_key(KeyEvent::from(KeyCode::Left));
    replay.on_key(KeyEvent::from(KeyCode::Left));

    [("title", title), ("playing", playing), ("game_over", game_over), ("replay", replay)]
}

#[test]
fn ui_text_dumps_match_pre_graphics_baseline() {
    let expected = [
        (
            Lang::En,
            [
                include_str!("ui_baseline/en/title.txt"),
                include_str!("ui_baseline/en/playing.txt"),
                include_str!("ui_baseline/en/game_over.txt"),
                include_str!("ui_baseline/en/replay.txt"),
            ],
        ),
        (
            Lang::Ja,
            [
                include_str!("ui_baseline/ja/title.txt"),
                include_str!("ui_baseline/ja/playing.txt"),
                include_str!("ui_baseline/ja/game_over.txt"),
                include_str!("ui_baseline/ja/replay.txt"),
            ],
        ),
    ];

    for (lang, expected) in expected {
        for ((name, app), expected) in baseline_screens(lang).into_iter().zip(expected) {
            let actual = render_at(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
            if name != "title" {
                assert_eq!(actual, expected, "{lang:?} {name}");
                continue;
            }

            // タイトルで変わってよいのは，操作の行の `a About` と右下のバージョンの 1 行だけ．
            let actual_lines = actual.lines().collect::<Vec<_>>();
            let expected_lines = expected.lines().collect::<Vec<_>>();
            assert_eq!(actual_lines.len(), expected_lines.len(), "{lang:?} {name}");
            let quit = Msg::Quit.text(lang);
            let quit_row = expected_lines
                .iter()
                .position(|line| line.contains(quit))
                .expect("baseline title has the quit row");
            let last_row = expected_lines.len() - 1;
            for (row, (actual, expected)) in actual_lines.iter().zip(&expected_lines).enumerate() {
                if row == quit_row {
                    let quit_end = expected.find(quit).unwrap() + quit.len();
                    assert_eq!(&actual[..quit_end], &expected[..quit_end], "{lang:?} title quit prefix");
                    assert!(actual.contains(Msg::About.text(lang)), "{lang:?} title lacks About: {actual}");
                    let actual_border = Line::raw(&actual[..actual.rfind('│').unwrap()]).width();
                    let expected_border = Line::raw(&expected[..expected.rfind('│').unwrap()]).width();
                    assert_eq!(actual_border, expected_border, "{lang:?} title quit border");
                    assert_eq!(
                        actual[actual.rfind('│').unwrap()..],
                        expected[expected.rfind('│').unwrap()..],
                        "{lang:?} title quit suffix"
                    );
                } else if row == last_row {
                    assert_eq!(expected.trim(), "", "{lang:?} baseline title bottom line");
                    assert_eq!(actual.trim(), short_version(), "{lang:?} title version");
                    assert!(actual.ends_with(&format!("{} ", short_version())), "{lang:?} {actual:?}");
                } else {
                    assert_eq!(*actual, *expected, "{lang:?} title row {row}");
                }
            }
        }
    }
}

/// 終局とリプレイの基準を書き直す（それ以外の基準は書き換えない）．操作の行や結果の枠を変えたときだけ使う．
#[test]
#[ignore = "rewrites tests/all/ui_baseline/{en,ja}/{game_over,replay}.txt"]
fn write_game_over_and_replay_baselines() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/all/ui_baseline");
    for (lang, dir) in [(Lang::En, "en"), (Lang::Ja, "ja")] {
        for (name, app) in baseline_screens(lang) {
            if name == "game_over" || name == "replay" {
                let path = root.join(dir).join(format!("{name}.txt"));
                std::fs::write(&path, render_at(&app, BASELINE_WIDTH, BASELINE_HEIGHT)).unwrap();
                println!("wrote {}", path.display());
            }
        }
    }
}
