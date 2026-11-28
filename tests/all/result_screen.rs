//! 終局の結果の枠（右の列全体）: 見出し・縮図とカード・推定の帯・凡例・悪手の数・キー．

use std::path::PathBuf;
use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use rs_connect_four::analysis::{ESTIMATE_DEPTH, TrailPoint, evaluation_trail};
use rs_connect_four::app::{App, ResultTrail, Screen};
use rs_connect_four::game::{BoardSize, Disc, Side};
use rs_connect_four::graphics::{CellPixels, GraphicsDetection, GraphicsMode, GraphicsReason};
use rs_connect_four::i18n::{Lang, Msg};
use rs_connect_four::record::{Record, parse};
use rs_connect_four::ui::board_image::board_cells;
use rs_connect_four::ui::result_image::{BandSegment, band_segments};
use rs_connect_four::ui::{draw, required_terminal_size, result_area, text_band};

use super::ui::render_at;

fn record(name: &str) -> Record {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
    parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 人間が a に縦 4 つで勝った直後の通常の対局．帯はこの場で求める．
fn human_win(lang: Lang, size: BoardSize) -> App {
    let mut app = App::with_size(size).with_lang(lang);
    app.start();
    for column in [0, 1, 0, 1, 0, 1, 0] {
        let side = app.game.to_move;
        let disc = app.game.disc_for(side);
        app.game.play(column).unwrap();
        app.log.push((side, disc, column));
    }
    app.screen = Screen::GameOver;
    app.message = Msg::HumanWins.text(lang).into();
    app.stats.wins = 3;
    app.stats.losses = 1;
    app.hints_used = 2;
    app.compute_result_trail_now();
    app
}

/// 棋譜を最後まで進めたリプレイの結果画面．帯はこの場で求める．
fn replay_end(lang: Lang, record: Record) -> App {
    let mut app = App::new_replay(record, Duration::from_millis(1_500), true, false, lang);
    app.on_key(KeyEvent::from(KeyCode::End));
    assert_eq!(app.screen, Screen::GameOver);
    app.compute_result_trail_now();
    app
}

/// 結果の枠の文字だけ（右の列）を行ごとに取り出す．
fn result_text(app: &App, width: u16, height: u16) -> String {
    let screen = render_at(app, width, height);
    let area = result_area(Rect::new(0, 0, width, height));
    screen
        .lines()
        .skip(usize::from(area.y))
        .take(usize::from(area.height))
        .map(|line| {
            let chars = line.chars().collect::<Vec<_>>();
            // 右の列は行の最後の 28 桁（全角を含んでも枠の文字は右端から数えられる）．
            let mut width_from_right = 0;
            let mut start = chars.len();
            while start > 0 && width_from_right < usize::from(area.width) {
                start -= 1;
                width_from_right += if !chars[start].is_ascii() && chars[start] as u32 > 0x2fff {
                    2
                } else {
                    1
                };
            }
            chars[start..].iter().collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_contains_all(text: &str, expected: &[String], context: &str) {
    for item in expected {
        assert!(text.contains(item.as_str()), "{context}: missing {item:?}\n{text}");
    }
}

fn legend_words(lang: Lang) -> Vec<String> {
    [Msg::Estimate, Msg::Ahead, Msg::Even, Msg::Behind, Msg::Blunder]
        .iter()
        .map(|message| message.text(lang).to_string())
        .collect()
}

#[test]
fn normal_result_keeps_every_text_whole_at_90x26_and_at_the_minimum_size() {
    for lang in [Lang::En, Lang::Ja] {
        let app = human_win(lang, BoardSize::default());
        let (min_width, min_height) = required_terminal_size(BoardSize::default());
        for (width, height) in [(90, 26), (min_width, min_height)] {
            let text = result_text(&app, width, height);
            let mut expected = vec![
                Msg::HumanWins.text(lang).to_string(),
                lang.moves_count(7),
                lang.board_card(7, 6),
                lang.difficulty_card(app.difficulty.label(lang)),
                Msg::SessionScore.text(lang).to_string(),
                lang.compact_stats(3, 1, 0),
                lang.hints_used(2),
                format!("{}  {} 0  CPU 1", Msg::Blunders.text(lang), lang.default_human_name()),
                Msg::NewGame.text(lang).to_string(),
                Msg::Title.text(lang).to_string(),
            ];
            expected.extend(legend_words(lang));
            assert_contains_all(&text, &expected, &format!("{lang:?} {width}x{height}"));
            // 7 手の帯（悪手は CPU の 6 手目 b）．
            assert_eq!(text.matches('■').count(), 6 + 3, "{lang:?}: six squares plus three in the legend\n{text}");
            assert_eq!(text.matches('▲').count(), 1 + 1, "{lang:?}: one blunder plus the legend\n{text}");
            // 終局中は情報・戦績・手の記録の枠を出さない．
            let screen = render_at(&app, width, height);
            assert!(!screen.contains(Msg::MoveLog.text(lang)), "{screen}");
            assert!(!screen.contains(Msg::Status.text(lang)), "{screen}");
        }
    }
}

#[test]
fn hints_appear_on_the_card_only_when_used() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = human_win(lang, BoardSize::default());
        app.hints_used = 0;
        let text = result_text(&app, 90, 26);
        assert!(!text.contains(Msg::HintsUsed.text(lang)), "{text}");
    }
}

#[test]
fn replay_result_omits_play_only_lines_and_lists_the_replay_keys() {
    for lang in [Lang::En, Lang::Ja] {
        let app = replay_end(lang, record("standard-red-wins.c4rec"));
        let (min_width, min_height) = required_terminal_size(app.game.size);
        for (width, height) in [(90, 26), (min_width, min_height)] {
            let text = result_text(&app, width, height);
            let mut expected = vec![
                lang.winner("Alice"),
                lang.moves_count(15),
                lang.board_card(7, 6),
                format!("{}  Alice 0  Bob 2", Msg::Blunders.text(lang)),
                Msg::BackOne.text(lang).to_string(),
                Msg::Beginning.text(lang).to_string(),
                Msg::Title.text(lang).to_string(),
                Msg::End.text(lang).to_string(),
            ];
            expected.extend(legend_words(lang));
            assert_contains_all(&text, &expected, &format!("{lang:?} {width}x{height}"));
            for forbidden in [
                Msg::Difficulty.text(lang),
                Msg::SessionScore.text(lang),
                Msg::HintsUsed.text(lang),
                Msg::NewGame.text(lang),
            ] {
                assert!(!text.contains(forbidden), "{lang:?}: {forbidden:?} in a replay\n{text}");
            }
            // 結果の枠のキーは `g/G`・`Home/End` ではなく `g`．
            assert!(!text.contains("Home"), "{text}");
            assert_eq!(text.matches('▲').count(), 2 + 1, "{lang:?}: two blunders plus the legend\n{text}");
        }
    }
}

#[test]
fn replay_help_row_uses_g_and_capital_g_and_lists_the_title_key() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = App::new_replay(record("standard-red-wins.c4rec"), Duration::from_millis(1_500), true, false, lang);
        app.on_key(KeyEvent::from(KeyCode::End));
        app.on_key(KeyEvent::from(KeyCode::Left));
        let (min_width, min_height) = required_terminal_size(app.game.size);
        for (width, height) in [(90, 26), (min_width, min_height)] {
            let screen = render_at(&app, width, height);
            let help = screen.lines().rev().take(4).collect::<Vec<_>>().join("\n");
            for item in [
                "g/G",
                Msg::BeginningEnd.text(lang),
                Msg::Title.text(lang),
                Msg::End.text(lang),
                Msg::PlayPause.text(lang),
                Msg::Speed.text(lang),
                Msg::Evaluation.text(lang),
            ] {
                assert!(help.contains(item), "{lang:?} {width}x{height}: missing {item:?}\n{help}");
            }
            assert!(!help.contains("Home/End"), "{help}");
        }
    }
}

#[test]
fn game_over_hides_the_side_panels_and_stepping_back_in_a_replay_restores_them() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = replay_end(lang, record("standard-red-wins.c4rec"));
        let end = render_at(&app, 90, 26);
        assert!(!end.contains(Msg::MoveLog.text(lang)), "{end}");
        assert!(!end.contains(Msg::Status.text(lang)), "{end}");
        assert!(end.contains(Msg::Estimate.text(lang)), "{end}");

        app.on_key(KeyEvent::from(KeyCode::Left));
        assert_eq!(app.screen, Screen::Playing);
        let back = render_at(&app, 90, 26);
        assert!(back.contains(Msg::MoveLog.text(lang)), "{back}");
        assert!(back.contains(Msg::Status.text(lang)), "{back}");
        assert!(!back.contains(Msg::Estimate.text(lang)), "{back}");
        assert!(!back.contains('╔'), "{back}");
    }
}

#[test]
fn the_band_shows_analyzing_until_the_estimate_arrives() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = App::new_replay(record("standard-red-wins.c4rec"), Duration::from_millis(1_500), true, false, lang);
        app.on_key(KeyEvent::from(KeyCode::End));
        assert_eq!(app.result_trail, ResultTrail::Solving);
        let solving = result_text(&app, 90, 26);
        assert!(solving.contains(Msg::Analyzing.text(lang)), "{solving}");
        assert!(!solving.contains(Msg::Blunders.text(lang)), "{solving}");
        // 凡例は «推定» と明記して計算中も出しておく．
        assert!(solving.contains(Msg::Estimate.text(lang)), "{solving}");

        assert!(app.wait_for_result_trail(Duration::from_secs(30)));
        let ready = result_text(&app, 90, 26);
        assert!(!ready.contains(Msg::Analyzing.text(lang)), "{ready}");
        assert!(ready.contains(Msg::Blunders.text(lang)), "{ready}");
        assert_eq!(ready.matches(['■', '▲']).count(), 15 + 4, "fifteen moves plus the legend\n{ready}");
    }
}

fn points_for(record: &Record) -> Vec<TrailPoint> {
    evaluation_trail(record.size, record.first, &record.moves, record.first, ESTIMATE_DEPTH)
}

#[test]
fn text_band_colours_squares_by_value_and_marks_blunders() {
    let record = record("standard-red-wins.c4rec");
    let points = points_for(&record);
    let segments = band_segments(&points, record.first, |side| if side == record.first { Disc::Red } else { Disc::Yellow });
    let line = text_band(&points, &segments, 26);
    assert_eq!(line.spans.len(), 15);
    for ((span, point), segment) in line.spans.iter().zip(&points).zip(&segments) {
        assert_eq!(span.content, if point.blunder { "▲" } else { "■" });
        assert_eq!(
            span.style.fg,
            Some(ratatui::style::Color::Rgb(segment.color.0, segment.color.1, segment.color.2))
        );
    }
}

#[test]
fn text_band_drops_the_oldest_moves_with_an_ellipsis() {
    let point = TrailPoint {
        mover: Side::Human,
        column: 0,
        value: rs_connect_four::game::Evaluation::Score(0),
        standing: rs_connect_four::analysis::Standing::Even,
        blunder: false,
    };
    let mut points = vec![point; 90];
    points[89].blunder = true;
    let segments = vec![
        BandSegment {
            color: (1, 2, 3),
            blunder: None
        };
        90
    ];
    let line = text_band(&points, &segments, 26);
    assert_eq!(line.width(), 26);
    assert_eq!(line.spans[0].content, "…");
    assert_eq!(line.spans.len(), 26);
    assert_eq!(line.spans[25].content, "▲", "the newest move is kept");
    assert_eq!(
        text_band(&points[..26], &segments[..26], 26).spans.len(),
        26,
        "26 moves fit without an ellipsis"
    );
}

fn graphics_on(app: &mut App) {
    app.set_graphics_detection(GraphicsDetection {
        mode: GraphicsMode::Kitty,
        cell_pixels: Some(CellPixels::new(9, 20)),
        reason: GraphicsReason::QueryUnavailable,
    });
}

fn render_buffer(app: &App, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    terminal.backend().buffer().clone()
}

/// 盤の画像の領域（文字の描画と同じ計算）．
fn board_image_rect(size: BoardSize, width: u16, height: u16) -> Rect {
    let area = Rect::new(0, 3, width - 28, height - 7);
    let (w, h) = (size.cols as u16 * 6, size.rows as u16 * 2 + 3);
    let content = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
    let (columns, rows) = board_cells(size);
    Rect::new(content.x, content.y + 1, columns, rows)
}

/// 画像を置いたセル（画像のエスケープ列を持つ）の位置．
fn image_anchors(buffer: &Buffer) -> Vec<(u16, u16)> {
    let width = buffer.area.width;
    buffer
        .content
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.symbol().starts_with('\u{1b}'))
        .map(|(index, _)| (index as u16 % width, index as u16 / width))
        .collect()
}

#[test]
fn the_board_image_and_the_result_images_never_overlap() {
    let sizes = [
        BoardSize::new(4, 4).unwrap(),
        BoardSize::new(5, 4).unwrap(),
        BoardSize::default(),
        BoardSize::new(8, 7).unwrap(),
        BoardSize::new(10, 9).unwrap(),
    ];
    for size in sizes {
        let (min_width, min_height) = required_terminal_size(size);
        let mut terminals = vec![(min_width, min_height), (min_width + 13, min_height + 4)];
        if min_width <= 90 && min_height <= 26 {
            terminals.push((90, 26));
        }
        for lang in [Lang::En, Lang::Ja] {
            for (width, height) in terminals.clone() {
                let mut app = human_win(lang, size);
                graphics_on(&mut app);
                let buffer = render_buffer(&app, width, height);
                let board = board_image_rect(size, width, height);
                let result = result_area(Rect::new(0, 0, width, height));
                assert!(board.right() <= result.x, "{size:?} {width}x{height}: board {board:?} result {result:?}");
                let anchors = image_anchors(&buffer);
                // 盤・縮図・帯の 3 枚（盤は画像の左上に置く）．
                assert_eq!(anchors.len(), 3, "{size:?} {width}x{height}: {anchors:?}");
                assert!(anchors.contains(&(board.x, board.y)), "{size:?} {width}x{height}: board image missing");
                for &(x, y) in anchors.iter().filter(|&&anchor| anchor != (board.x, board.y)) {
                    assert!(
                        x > result.x && x < result.right() - 1 && y > result.y && y < result.bottom() - 1,
                        "{size:?} {width}x{height}: result image at ({x}, {y}) outside {result:?}"
                    );
                }
                assert_eq!(app.result_images.borrow().build_count(), 2, "{size:?} {width}x{height}");
                // 結果の枠の文字（見出し・凡例）は画像を使っても出る．
                let text = render_at(&app, width, height);
                assert!(text.contains(Msg::Estimate.text(lang)), "{size:?} {width}x{height}\n{text}");
            }
        }
    }
}

#[test]
fn result_images_are_not_used_without_graphics() {
    let app = human_win(Lang::En, BoardSize::default());
    let buffer = render_buffer(&app, 90, 26);
    assert!(image_anchors(&buffer).is_empty());
    assert!(app.result_images.borrow().is_empty());
}

/// 受け皿（画像なし）の結果画面とリプレイの途中の画面を 90×26 で書き出す（目で確かめる用）．
#[test]
#[ignore = "screen dump for visual inspection"]
fn dump_result_fallback_screens() {
    for lang in [Lang::En, Lang::Ja] {
        let normal = human_win(lang, BoardSize::default());
        println!("== {lang:?} normal result 90x26\n{}", render_at(&normal, 90, 26));
        let replay = replay_end(lang, record("standard-red-wins.c4rec"));
        println!("== {lang:?} replay result 90x26\n{}", render_at(&replay, 90, 26));
        let mut midway = App::new_replay(record("standard-red-wins.c4rec"), Duration::from_millis(1_500), true, false, lang);
        midway.on_key(KeyEvent::from(KeyCode::End));
        for _ in 0..5 {
            midway.on_key(KeyEvent::from(KeyCode::Left));
        }
        println!("== {lang:?} replay midway 90x26\n{}", render_at(&midway, 90, 26));
    }
}
