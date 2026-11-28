use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::style::Color;
use ratatui::text::Line;
use rs_connect_four::ai::Difficulty;
use rs_connect_four::app::{Analysis, App, Hint, Particle, Placement, Screen};
use rs_connect_four::game::{BoardSize, Cell, Disc, Evaluation, Game, Side};
use rs_connect_four::i18n::{Lang, Msg};
use rs_connect_four::record::Record;
use rs_connect_four::search::SearchResult;
use rs_connect_four::ui::{MIN_HEIGHT, MIN_WIDTH, draw, required_terminal_size};

fn render(app: &App) -> String {
    let (width, height) = required_terminal_size(app.game.size);
    render_at(app, width, height)
}

pub(crate) fn render_at(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut output = String::new();
    for y in 0..height {
        let mut skip = 0;
        for x in 0..width {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let symbol = buffer[(x, y)].symbol();
            output.push_str(symbol);
            skip = symbol
                .chars()
                .map(|character| if !character.is_ascii() && character as u32 > 0x2fff { 2 } else { 1 })
                .sum::<usize>()
                .saturating_sub(1);
        }
        output.push('\n');
    }
    for line in output.lines() {
        assert!(Line::raw(line).width() <= usize::from(width), "line exceeds {width} columns: {line:?}");
    }
    output
}

fn render_buffer(app: &App) -> Buffer {
    let (width, height) = required_terminal_size(app.game.size);
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    terminal.backend().buffer().clone()
}

fn game(size: BoardSize, first: Side, moves: &[usize]) -> Game {
    let mut game = Game::new(size, first);
    for &column in moves {
        game.play(column).unwrap();
    }
    game
}

fn record(size: BoardSize, complete: bool) -> Record {
    Record {
        size,
        first: Side::Human,
        names: [Some("Alice".into()), Some("Bob".into())],
        moves: if complete { vec![0, 1, 0, 1, 0, 1, 0] } else { vec![0, 1, 0] },
    }
}

#[test]
fn required_sizes_cover_all_supported_extremes() {
    assert_eq!(required_terminal_size(BoardSize::default()), (MIN_WIDTH, MIN_HEIGHT));
    let default = required_terminal_size(BoardSize::default());
    assert!(default.0 <= 80 && default.1 <= 24);
    let maximum = required_terminal_size(BoardSize::new(10, 9).unwrap());
    assert!(maximum.0 <= 100 && maximum.1 <= 32, "{maximum:?}");

    for size in [BoardSize::new(4, 4).unwrap(), BoardSize::default(), BoardSize::new(10, 9).unwrap()] {
        let (width, height) = required_terminal_size(size);
        assert!(width >= size.cols as u16 * 6);
        assert!(height >= size.rows as u16 * 2);
    }
}

#[test]
fn supported_sizes_render_title_playing_analysis_and_animations() {
    for size in [BoardSize::new(4, 4).unwrap(), BoardSize::default(), BoardSize::new(10, 9).unwrap()] {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::with_size(size).with_lang(lang);
            let title = render(&app);
            assert!(title.contains("rs-connect-four"), "{size:?}\n{title}");
            assert!(title.contains(Msg::BoardSize.text(lang)), "{size:?}\n{title}");
            assert!(title.contains(Msg::Language.text(lang)), "{size:?}\n{title}");

            app.start();
            app.game.play(size.cols / 2).unwrap();
            app.log.push((Side::Human, Disc::Red, size.cols / 2));
            app.cursor = size.cols / 2;
            let falling = if lang == Lang::En { "Falling" } else { "落下中" };
            app.message = falling.into();
            app.placement = Some(Placement {
                cell: Cell::new(size.cols / 2, 0),
                disc: Disc::Red,
                by: Side::Human,
                started: Instant::now(),
                duration: Duration::from_secs(2),
            });
            app.hint = Hint::Moves {
                columns: vec![size.cols / 2],
                evaluation: Evaluation::Score(12),
            };
            app.particles.push(Particle {
                x: 0.5,
                y: 0.5,
                vx: 0.0,
                vy: 0.0,
                glyph: '*',
                color: (120, 200, 255),
            });
            let playing = render(&app);
            assert!(playing.contains(Msg::MoveLog.text(lang)), "{size:?}\n{playing}");
            assert!(playing.contains(Msg::SessionScore.text(lang)), "{size:?}\n{playing}");
            assert!(playing.contains(falling), "{size:?}\n{playing}");

            app.show_evaluation = true;
            app.analysis = Analysis::Thinking { job_id: 1, for_hint: false };
            let thinking = render(&app);
            assert!(thinking.contains('…'), "{size:?}\n{thinking}");

            let mut evaluations = vec![Some(Evaluation::Unknown); size.cols];
            evaluations[0] = Some(Evaluation::Win(3));
            evaluations[1] = Some(Evaluation::Loss(7));
            evaluations[2] = Some(Evaluation::Score(12));
            if size.cols > 4 {
                evaluations[4] = Some(Evaluation::Score(-5));
            }
            app.analysis = Analysis::Ready(SearchResult {
                evaluations,
                completed_depth: 4,
                exhaustive: false,
            });
            let ready = render(&app);
            for label in [
                lang.evaluation(Msg::EvalWin, 3),
                lang.evaluation(Msg::EvalLoss, 7),
                "+12".into(),
                "?".into(),
            ] {
                assert!(ready.contains(&label), "missing {label:?} for {size:?}\n{ready}");
            }
            if size.cols > 4 {
                assert!(ready.contains("-5"), "{size:?}\n{ready}");
            }
        }
    }
}

#[test]
fn terminal_one_cell_too_small_shows_resize_guide() {
    for size in [BoardSize::new(4, 4).unwrap(), BoardSize::default(), BoardSize::new(10, 9).unwrap()] {
        for (lang, expected) in [(Lang::En, "Resize the terminal"), (Lang::Ja, "以上に広げてください")] {
            let app = App::with_size(size).with_lang(lang);
            let (width, height) = required_terminal_size(size);
            let output = render_at(&app, width - 1, height - 1);
            assert!(output.contains(expected), "{size:?}\n{output}");
        }
    }
}

#[test]
fn game_over_win_loss_draw_and_flashing_line_render() {
    for size in [BoardSize::new(4, 4).unwrap(), BoardSize::default(), BoardSize::new(10, 9).unwrap()] {
        for lang in [Lang::En, Lang::Ja] {
            let mut won = App::with_size(size).with_lang(lang);
            won.game = game(size, Side::Human, &[0, 1, 0, 1, 0, 1, 0]);
            won.screen = Screen::GameOver;
            won.message = Msg::HumanWins.text(lang).into();
            won.frame = 0;
            assert!(render(&won).contains(Msg::HumanWins.text(lang)));
            won.frame = 8;
            assert!(render(&won).contains(Msg::HumanWins.text(lang)));

            let mut lost = App::with_size(size).with_lang(lang);
            lost.game = game(size, Side::Cpu, &[0, 1, 0, 1, 0, 1, 0]);
            lost.screen = Screen::GameOver;
            lost.message = Msg::CpuWins.text(lang).into();
            assert!(render(&lost).contains(Msg::CpuWins.text(lang)));
        }
    }

    let size = BoardSize::new(4, 4).unwrap();
    for lang in [Lang::En, Lang::Ja] {
        let mut draw_app = App::with_size(size).with_lang(lang);
        draw_app.game = game(size, Side::Human, &[0, 2, 1, 3, 2, 0, 3, 1, 0, 2, 1, 3, 2, 0, 3, 1]);
        draw_app.screen = Screen::GameOver;
        draw_app.message = Msg::Draw.text(lang).into();
        assert!(render(&draw_app).contains(Msg::Draw.text(lang)));
    }
}

#[test]
fn replay_midway_complete_and_unfinished_render_for_every_size() {
    for size in [BoardSize::new(4, 4).unwrap(), BoardSize::default(), BoardSize::new(10, 9).unwrap()] {
        for lang in [Lang::En, Lang::Ja] {
            let mut midway = App::new_replay(record(size, true), Duration::from_millis(1_500), true, false, lang);
            midway.on_key(KeyEvent::from(KeyCode::Right));
            let midway_screen = render(&midway);
            assert!(midway_screen.contains(Msg::Paused.text(lang)), "{size:?}\n{midway_screen}");
            assert!(midway_screen.contains("1/7"), "{size:?}\n{midway_screen}");

            let mut complete = App::new_replay(record(size, true), Duration::from_millis(1_500), true, false, lang);
            complete.on_key(KeyEvent::from(KeyCode::End));
            assert!(render(&complete).contains(&lang.winner("Alice")));

            let mut unfinished = App::new_replay(record(size, false), Duration::from_millis(1_500), true, false, lang);
            unfinished.on_key(KeyEvent::from(KeyCode::End));
            assert!(render(&unfinished).contains(Msg::EndOfRecord.text(lang)));
        }
    }
}

#[test]
fn normal_and_replay_headers_keep_turn_and_move_progress_separate() {
    let size = BoardSize::default();
    for lang in [Lang::En, Lang::Ja] {
        let mut normal = App::with_size(size).with_lang(lang);
        normal.start();
        let normal_screen = render(&normal);
        let normal_turn = lang.turn(lang.default_human_name(), Disc::Red.label(lang));
        assert!(normal_screen.contains(&normal_turn), "{normal_screen}");

        let mut replay = App::new_replay(record(size, true), Duration::from_millis(1_500), true, false, lang);
        replay.on_key(KeyEvent::from(KeyCode::Right));
        let replay_screen = render(&replay);
        let progress = lang.replay_progress(1, 7);
        assert!(replay_screen.contains(&progress), "{replay_screen}");
        assert!(
            !replay_screen.contains(&format!("{} {progress}", Msg::Turn.text(lang))),
            "replay progress was rendered as a turn value:\n{replay_screen}"
        );
        assert!(
            !replay_screen.contains(&normal_turn),
            "normal turn wording leaked into replay:\n{replay_screen}"
        );
    }
}

#[test]
fn replay_status_omits_hint_and_human_directed_messages() {
    let size = BoardSize::default();
    for lang in [Lang::En, Lang::Ja] {
        let mut replay = App::new_replay(record(size, true), Duration::from_millis(1_500), true, false, lang);
        let start = render(&replay);
        replay.on_key(KeyEvent::from(KeyCode::Right));
        let midway = render(&replay);
        replay.on_key(KeyEvent::from(KeyCode::End));
        let end = render(&replay);

        for screen in [&start, &midway, &end] {
            for forbidden in [
                format!("h: {}", Msg::Hint.text(lang)),
                Msg::HumanTurn.text(lang).to_string(),
                Msg::CpuThinking.text(lang).to_string(),
                Msg::HumanWins.text(lang).to_string(),
                Msg::CpuWins.text(lang).to_string(),
                "Congratulations".into(),
                "おめでとう".into(),
                lang.default_human_name().into(),
            ] {
                assert!(!screen.contains(&forbidden), "{forbidden:?} leaked into named replay:\n{screen}");
            }
        }
        assert!(start.contains("Alice") && start.contains("Bob"), "{start}");
        assert!(midway.contains("Alice") && midway.contains("Bob"), "{midway}");
        assert!(end.contains(&lang.winner("Alice")), "{end}");

        let unnamed = Record {
            size,
            first: Side::Human,
            names: [None, None],
            moves: vec![3, 2],
        };
        let unnamed = App::new_replay(unnamed, Duration::from_millis(1_500), true, false, lang);
        let unnamed_screen = render(&unnamed);
        assert!(unnamed_screen.contains(lang.default_human_name()), "{unnamed_screen}");
        assert!(!unnamed_screen.contains(Msg::HumanTurn.text(lang)), "{unnamed_screen}");
        assert!(!unnamed_screen.contains(Msg::HumanWins.text(lang)), "{unnamed_screen}");
    }
}

#[test]
fn replay_omits_play_only_difficulty_and_session_score() {
    let size = BoardSize::default();
    for lang in [Lang::En, Lang::Ja] {
        let mut normal = App::with_size(size).with_lang(lang);
        normal.start();
        let normal_screen = render(&normal);
        assert!(normal_screen.contains(Msg::Difficulty.text(lang)), "{normal_screen}");
        assert!(normal_screen.contains(Msg::SessionScore.text(lang)), "{normal_screen}");

        let replay = App::new_replay(record(size, true), Duration::from_millis(1_500), true, false, lang);
        let replay_screen = render(&replay);
        assert!(!replay_screen.contains(Msg::Difficulty.text(lang)), "{replay_screen}");
        assert!(!replay_screen.contains(Msg::SessionScore.text(lang)), "{replay_screen}");
    }
}

#[test]
fn replay_header_finishes_at_end_and_returns_to_playing_after_step_back() {
    let size = BoardSize::default();
    for (lang, finished) in [(Lang::En, "Finished"), (Lang::Ja, "再生終了")] {
        for paused in [false, true] {
            let mut replay = App::new_replay(record(size, true), Duration::from_millis(1_500), paused, false, lang);
            replay.on_key(KeyEvent::from(KeyCode::End));
            let end = render(&replay);
            assert!(end.contains(finished), "{end}");
            assert!(!end.contains(Msg::Playing.text(lang)), "{end}");
            assert!(!end.contains(Msg::Paused.text(lang)), "{end}");
        }

        let mut replay = App::new_replay(record(size, true), Duration::from_millis(1_500), false, false, lang);
        replay.on_key(KeyEvent::from(KeyCode::End));
        replay.on_key(KeyEvent::from(KeyCode::Left));
        let stepped_back = render(&replay);
        assert!(stepped_back.contains(Msg::Playing.text(lang)), "{stepped_back}");
        assert!(!stepped_back.contains(finished), "{stepped_back}");
    }
}

#[test]
fn result_panel_stays_beside_board_and_preserves_winning_cells() {
    const SIDE_WIDTH: u16 = 28;
    let size = BoardSize::default();
    for lang in [Lang::En, Lang::Ja] {
        for replay in [false, true] {
            let mut app = if replay {
                let horizontal_win = Record {
                    size,
                    first: Side::Human,
                    names: [Some("Alice".into()), Some("Bob".into())],
                    moves: vec![0, 0, 1, 1, 2, 2, 3],
                };
                let mut app = App::new_replay(horizontal_win, Duration::from_millis(1_500), true, false, lang);
                app.on_key(KeyEvent::from(KeyCode::End));
                app
            } else {
                let mut app = App::with_size(size).with_lang(lang);
                app.game = game(size, Side::Human, &[0, 0, 1, 1, 2, 2, 3]);
                app.screen = Screen::GameOver;
                app.message = Msg::HumanWins.text(lang).into();
                app
            };
            app.frame = 0;

            let buffer = render_buffer(&app);
            let panel_x = buffer
                .content
                .iter()
                .enumerate()
                .find_map(|(index, cell)| (cell.symbol() == "╔").then_some(index as u16 % buffer.area.width))
                .expect("result panel top-left corner");
            let panel_y = buffer
                .content
                .iter()
                .enumerate()
                .find_map(|(index, cell)| (cell.symbol() == "╔").then_some(index as u16 / buffer.area.width))
                .expect("result panel top-left corner");
            assert!(
                panel_x >= buffer.area.width - SIDE_WIDTH,
                "panel x={panel_x}, width={}\n{}",
                buffer.area.width,
                render(&app)
            );
            assert_eq!(panel_y, 3, "result panel must start at the top of the side column\n{}", render(&app));

            let board_width = buffer.area.width - SIDE_WIDTH;
            let middle_height = buffer.area.height - 7;
            let content_x = (board_width - size.cols as u16 * 6) / 2;
            let content_y = 3 + (middle_height - (size.rows as u16 * 2 + 3)) / 2;
            let bottom_row_y = content_y + 2 + (size.rows as u16 - 1) * 2;
            let red_disc_top = Color::Rgb(193, 178, 255);
            for column in 0..4 {
                let center_x = content_x + column * 6 + 2;
                assert_eq!(
                    buffer[(center_x, bottom_row_y)].bg,
                    red_disc_top,
                    "winning disc at column {column} was covered\n{}",
                    render(&app)
                );
            }
        }
    }
}

#[test]
fn game_over_hides_move_log_in_normal_and_replay_and_step_back_restores_it() {
    let size = BoardSize::default();
    for lang in [Lang::En, Lang::Ja] {
        let mut normal = App::with_size(size).with_lang(lang);
        normal.game = game(size, Side::Human, &[0, 0, 1, 1, 2, 2, 3]);
        normal.log = normal
            .game
            .history
            .iter()
            .map(|&(side, column)| (side, normal.game.disc_for(side), column))
            .collect();
        normal.screen = Screen::GameOver;
        normal.message = Msg::HumanWins.text(lang).into();

        let mut replay = App::new_replay(
            Record {
                size,
                first: Side::Human,
                names: [Some("Alice".into()), Some("Bob".into())],
                moves: vec![0, 0, 1, 1, 2, 2, 3],
            },
            Duration::from_millis(1_500),
            true,
            false,
            lang,
        );
        replay.on_key(KeyEvent::from(KeyCode::End));

        // 終局中は右の列全体が結果の枠になり，手の記録は出さない．
        for app in [&normal, &replay] {
            let screen = render(app);
            assert!(!screen.contains(Msg::MoveLog.text(lang)), "move log shown at game over:\n{screen}");
        }
        // リプレイで最後の局面から戻ると元の右の列（手の記録）に戻る．
        replay.on_key(KeyEvent::from(KeyCode::Left));
        let screen = render(&replay);
        assert!(screen.contains(Msg::MoveLog.text(lang)), "move log panel missing:\n{screen}");
        let last_move = screen.lines().find(|line| line.contains("6.")).expect("last move row");
        assert!(last_move.contains("c"), "last move column missing from {last_move:?}\n{screen}");
    }
}

#[test]
fn result_text_is_complete_at_minimum_size_in_both_languages() {
    let size = BoardSize::default();
    for lang in [Lang::En, Lang::Ja] {
        let mut normal = App::with_size(size).with_lang(lang);
        normal.game = game(size, Side::Human, &[0, 0, 1, 1, 2, 2, 3]);
        normal.screen = Screen::GameOver;
        normal.message = Msg::HumanWins.text(lang).into();
        let normal_screen = render(&normal);
        for expected in [
            Msg::HumanWins.text(lang).to_string(),
            lang.moves_count(7),
            Msg::NewGame.text(lang).to_string(),
            Msg::Title.text(lang).to_string(),
        ] {
            assert!(normal_screen.contains(&expected), "missing {expected:?}\n{normal_screen}");
        }

        let mut replay = App::new_replay(record(size, true), Duration::from_millis(1_500), true, false, lang);
        replay.on_key(KeyEvent::from(KeyCode::End));
        let replay_screen = render(&replay);
        for expected in [
            lang.winner("Alice"),
            lang.moves_count(7),
            Msg::BackOne.text(lang).to_string(),
            Msg::Beginning.text(lang).to_string(),
            Msg::Title.text(lang).to_string(),
            Msg::End.text(lang).to_string(),
        ] {
            assert!(replay_screen.contains(&expected), "missing {expected:?}\n{replay_screen}");
        }
    }
}

#[test]
#[ignore = "screen dump for visual inspection"]
fn dump_representative_screens() {
    let mut app = App::new();
    println!("{}", render(&app));
    app.start();
    app.show_evaluation = true;
    app.analysis = Analysis::Thinking { job_id: 1, for_hint: false };
    println!("{}", render(&app));

    for lang in [Lang::En, Lang::Ja] {
        let mut replay = App::new_replay(record(BoardSize::default(), true), Duration::from_millis(1_500), true, false, lang);
        replay.on_key(KeyEvent::from(KeyCode::End));
        println!("{}", render(&replay));
    }
}

#[test]
#[ignore = "real-time CPU integration exercise"]
fn plays_a_complete_small_game_against_cpu() {
    let size = BoardSize::new(4, 4).unwrap();
    let mut app = App::with_size(size);
    app.first = Side::Cpu;
    app.difficulty = Difficulty::Easy;
    app.start();
    let started = Instant::now();
    while app.screen == Screen::Playing && started.elapsed() < Duration::from_secs(25) {
        if app.human_can_act()
            && let Some(column) = app.game.legal_moves().first().copied()
        {
            app.cursor = column;
            app.on_key(KeyEvent::from(KeyCode::Enter));
        }
        app.on_tick();
        let _ = render(&app);
        std::thread::sleep(Duration::from_millis(33));
    }
    assert_eq!(app.screen, Screen::GameOver, "{}", app.message);
}
