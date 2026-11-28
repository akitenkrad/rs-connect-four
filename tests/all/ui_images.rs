//! 画像を使うときの画面: 盤とタイトルロゴの領域には文字を書かず，評価の行と列の名前の行は文字のまま出す．
//!
//! 画素そのもののテストは `src/ui/board_image.rs`・`src/ui/title_image.rs` の単体テストにある．

use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use rs_connect_four::app::{Analysis, App, Particle, Placement, Screen};
use rs_connect_four::game::{BoardSize, Cell, Disc, Evaluation, Side};
use rs_connect_four::graphics::{CellPixels, GraphicsDetection, GraphicsMode, GraphicsReason};
use rs_connect_four::i18n::{Lang, Msg};
use rs_connect_four::record::Record;
use rs_connect_four::search::SearchResult;
use rs_connect_four::ui::board_image::board_cells;
use rs_connect_four::ui::{draw, required_terminal_size};

use super::ui::render_at as render_text;

/// 画面の文字のダンプ．画像を置いたセル（画像のエスケープ列か，飛ばすセル）は空白にする．
fn render_at(app: &App, width: u16, height: u16) -> String {
    let buffer = render_buffer(app, width, height);
    let mut output = String::new();
    for y in 0..height {
        let mut skip = 0;
        for x in 0..width {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let cell = &buffer[(x, y)];
            if cell.diff_option == ratatui::buffer::CellDiffOption::Skip || cell.symbol().starts_with('\u{1b}') {
                output.push(' ');
                continue;
            }
            let symbol = cell.symbol();
            output.push_str(symbol);
            skip = symbol
                .chars()
                .map(|character| if !character.is_ascii() && character as u32 > 0x2fff { 2 } else { 1 })
                .sum::<usize>()
                .saturating_sub(1);
        }
        output.push('\n');
    }
    output
}

const BG: Color = Color::Rgb(16, 16, 26);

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

/// 盤の «評価の行から列の名前の行まで» の領域（文字の描画と同じ計算）．
fn board_content(size: BoardSize, width: u16, height: u16) -> Rect {
    let area = Rect::new(0, 3, width - 28, height - 7);
    let (w, h) = (size.cols as u16 * 6, size.rows as u16 * 2 + 3);
    Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h)
}

/// 盤の画像の領域．
fn image_rect(size: BoardSize, width: u16, height: u16) -> Rect {
    let content = board_content(size, width, height);
    let (columns, rows) = board_cells(size);
    Rect::new(content.x, content.y + 1, columns, rows)
}

/// 領域の中で，文字の円盤・セルの背景（背景色以外の bg）か `●` を持つセルの数．
fn text_board_cells(buffer: &Buffer, rect: Rect) -> usize {
    (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let cell = &buffer[(x, y)];
            cell.bg != BG || cell.symbol().contains('●') || cell.symbol() == "*"
        })
        .count()
}

fn sizes() -> [BoardSize; 3] {
    [BoardSize::new(4, 4).unwrap(), BoardSize::default(), BoardSize::new(10, 9).unwrap()]
}

fn playing_app(size: BoardSize, lang: Lang) -> App {
    let mut app = App::with_size(size).with_lang(lang);
    app.first = Side::Human;
    app.start();
    for column in [0, 1, 1] {
        let side = app.game.to_move;
        let disc = app.game.disc_for(side);
        app.game.play(column).unwrap();
        app.log.push((side, disc, column));
    }
    // 人の手番に戻す．
    let side = app.game.to_move;
    let disc = app.game.disc_for(side);
    app.game.play(2).unwrap();
    app.log.push((side, disc, 2));
    app.cursor = 1;
    app.show_evaluation = true;
    let mut evaluations = vec![Some(Evaluation::Score(0)); size.cols];
    evaluations[0] = Some(Evaluation::Win(3));
    evaluations[1] = Some(Evaluation::Loss(4));
    app.analysis = Analysis::Ready(SearchResult {
        evaluations,
        completed_depth: 6,
        exhaustive: false,
    });
    assert!(app.human_can_act());
    app
}

#[test]
fn default_board_image_area_at_the_baseline_size() {
    assert_eq!(image_rect(BoardSize::default(), 90, 26), Rect::new(10, 6, 42, 13));
}

#[test]
fn board_is_an_image_with_text_evaluations_and_column_names() {
    for size in sizes() {
        let (width, height) = required_terminal_size(size);
        for (width, height) in [(width, height), (width + 18, height + 4)] {
            for lang in [Lang::En, Lang::Ja] {
                let mut app = playing_app(size, lang);
                let rect = image_rect(size, width, height);
                let text = render_text(&app, width, height);
                assert!(text_board_cells(&render_buffer(&app, width, height), rect) > 0, "{size:?}");
                assert!(app.board_images.borrow().is_empty(), "image built without graphics");

                graphics_on(&mut app);
                let buffer = render_buffer(&app, width, height);
                assert_eq!(text_board_cells(&buffer, rect), 0, "{size:?} {lang:?}: text discs under the board image");
                assert_eq!(app.board_images.borrow().build_count(), 1);
                let screen = render_at(&app, width, height);
                assert_eq!(app.board_images.borrow().build_count(), 1, "the same board was rebuilt");

                // 評価の行と列の名前の行は文字のまま（文字の描画と同じ）．
                let evaluation_y = usize::from(rect.y - 1);
                let names_y = usize::from(rect.bottom());
                for row in [evaluation_y, names_y] {
                    assert_eq!(screen.lines().nth(row), text.lines().nth(row), "{size:?} {lang:?} row {row}");
                }
                let evaluations = screen.lines().nth(evaluation_y).unwrap();
                assert!(evaluations.contains(&lang.evaluation(Msg::EvalWin, 3)), "{evaluations}");
                assert!(evaluations.contains(&lang.evaluation(Msg::EvalLoss, 4)), "{evaluations}");
                let names = screen.lines().nth(names_y).unwrap();
                for name in ["a 1", "b 2", "c 3", "d 4"] {
                    assert!(names.contains(name), "{names}");
                }
                // 盤の外（状況行・右の列）は文字の描画と同じ．
                for row in 0..usize::from(rect.y - 1) {
                    assert_eq!(screen.lines().nth(row), text.lines().nth(row), "{size:?} {lang:?} row {row}");
                }

                // 列を動かすと作り直す．
                app.on_key(ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Right));
                render_buffer(&app, width, height);
                assert_eq!(app.board_images.borrow().build_count(), 2);
            }
        }
    }
}

#[test]
fn falling_disc_and_particles_stay_off_the_board_image() {
    let size = BoardSize::default();
    let (width, height) = (90, 26);
    let mut app = playing_app(size, Lang::En);
    graphics_on(&mut app);
    app.game.play(3).unwrap();
    app.placement = Some(Placement {
        cell: Cell::new(3, 0),
        disc: Disc::Red,
        by: Side::Human,
        started: Instant::now(),
        duration: Duration::from_secs(60),
    });
    let rect = image_rect(size, width, height);
    // 画像の領域の中と外に 1 つずつ紙吹雪を置く．
    for (x, y) in [(rect.x + 3, rect.y + 2), (1, rect.y + 2)] {
        app.particles.push(Particle {
            x: (f32::from(x) + 0.5) / f32::from(width),
            y: (f32::from(y) + 0.5) / f32::from(height),
            vx: 0.0,
            vy: 0.0,
            glyph: '*',
            color: (120, 200, 255),
        });
    }
    let buffer = render_buffer(&app, width, height);
    assert_eq!(text_board_cells(&buffer, rect), 0, "text drawn on the board image");
    assert_eq!(buffer[(1, rect.y + 2)].symbol(), "*", "particle outside the image is missing");
    assert_eq!(app.board_images.borrow().build_count(), 1);
}

#[test]
fn game_over_and_replay_draw_the_board_as_an_image() {
    for lang in [Lang::En, Lang::Ja] {
        let size = BoardSize::default();
        let mut won = App::with_size(size).with_lang(lang);
        won.first = Side::Human;
        won.start();
        for column in [0, 1, 0, 1, 0, 1, 0] {
            won.game.play(column).unwrap();
        }
        won.screen = Screen::GameOver;
        won.message = Msg::HumanWins.text(lang).into();
        let rect = image_rect(size, 90, 26);
        let text = render_text(&won, 90, 26);
        graphics_on(&mut won);
        for frame in [0, 8] {
            won.frame = frame;
            let buffer = render_buffer(&won, 90, 26);
            assert_eq!(text_board_cells(&buffer, rect), 0, "{lang:?}");
        }
        assert_eq!(won.board_images.borrow().build_count(), 1, "the winning line must not flash");
        let screen = render_at(&won, 90, 26);
        assert!(screen.contains(Msg::HumanWins.text(lang)), "{screen}");
        assert_eq!(
            screen.lines().nth(usize::from(rect.bottom())),
            text.lines().nth(usize::from(rect.bottom()))
        );

        let record = Record {
            size: BoardSize::new(5, 4).unwrap(),
            first: Side::Human,
            names: [Some("Alice".into()), Some("Bob".into())],
            moves: vec![0, 1, 2, 3],
        };
        let mut replay = App::new_replay(record, Duration::from_millis(1_500), true, false, lang);
        replay.on_key(ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::End));
        let (width, height) = required_terminal_size(replay.game.size);
        let rect = image_rect(replay.game.size, width, height);
        graphics_on(&mut replay);
        let buffer = render_buffer(&replay, width, height);
        assert_eq!(text_board_cells(&buffer, rect), 0, "{lang:?} replay");
        assert_eq!(replay.board_images.borrow().build_count(), 1);
    }
}

#[test]
fn title_logo_is_an_image_and_falls_back_to_text_without_graphics() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = App::new().with_lang(lang);
        let text = render_text(&app, 90, 26);
        let logo_row = text.lines().position(|line| line.contains("CONNECT FOUR")).expect("text logo");
        graphics_on(&mut app);
        let screen = render_at(&app, 90, 26);
        for row in logo_row..logo_row + 3 {
            let line = screen.lines().nth(row).unwrap();
            assert!(
                !line.contains("CONNECT") && !line.contains('●'),
                "{lang:?} text logo under the image: {line}"
            );
        }
        // ロゴ以外の行は文字の描画と同じ（文字の基準を変えない）．
        for (row, (actual, expected)) in screen.lines().zip(text.lines()).enumerate() {
            if !(logo_row..logo_row + 3).contains(&row) {
                assert_eq!(actual, expected, "{lang:?} row {row}");
            }
        }
        assert_eq!(app.title_images.borrow().build_count(), 1);
        app.frame = 18;
        render_at(&app, 90, 26);
        assert_eq!(app.title_images.borrow().build_count(), 1, "the logo was rebuilt");
    }
}
