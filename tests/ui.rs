use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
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

fn render_at(app: &App, width: u16, height: u16) -> String {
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
#[ignore = "screen dump for visual inspection"]
fn dump_representative_screens() {
    let mut app = App::new();
    println!("{}", render(&app));
    app.start();
    app.show_evaluation = true;
    app.analysis = Analysis::Thinking { job_id: 1, for_hint: false };
    println!("{}", render(&app));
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
