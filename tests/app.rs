use std::fs;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rs_connect_four::ai::Difficulty;
use rs_connect_four::app::{Analysis, App, Hint, Mode, Screen};
use rs_connect_four::game::{BoardSize, Disc, Side};
use rs_connect_four::i18n::Lang;
use rs_connect_four::record::{Record, parse};

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::from(code));
}

fn record() -> Record {
    Record {
        size: BoardSize::new(7, 6).unwrap(),
        first: Side::Human,
        names: [Some("Alice".into()), Some("Bob".into())],
        moves: vec![3, 2, 3, 2, 3, 2, 3],
    }
}

#[test]
fn title_settings_cycle_difficulty_first_and_board_presets() {
    let mut app = App::new();
    assert_eq!(app.game.size, BoardSize::default());
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.difficulty, Difficulty::Strong);
    press(&mut app, KeyCode::Char('f'));
    assert_eq!(app.first, Side::Cpu);
    press(&mut app, KeyCode::Char('z'));
    assert_eq!(app.game.size, BoardSize::new(6, 5).unwrap());
}

#[test]
fn number_keys_select_then_confirm_and_disc_falls_to_bottom() {
    let mut app = App::new();
    app.start();
    press(&mut app, KeyCode::Char('4'));
    assert!(app.game.history.is_empty());
    assert_eq!(app.cursor, 3);
    press(&mut app, KeyCode::Char('4'));
    assert_eq!(app.game.history, vec![(Side::Human, 3)]);
    assert_eq!(app.game.disc_at(rs_connect_four::game::Cell::new(3, 0)), Some(Disc::Red));
    assert!(app.placement.is_some());
}

#[test]
fn replay_navigation_always_matches_record_game_at() {
    let record = record();
    let mut app = App::new_replay(record.clone(), Duration::from_millis(200), true, false, Lang::En);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.replay().unwrap().position, 1);
    assert_eq!(app.game, record.game_at(1).unwrap());
    press(&mut app, KeyCode::Left);
    assert_eq!(app.game, record.game_at(0).unwrap());
    assert!(app.placement.is_none());
    press(&mut app, KeyCode::End);
    assert_eq!(app.game, record.game_at(record.moves.len()).unwrap());
    press(&mut app, KeyCode::Home);
    assert_eq!(app.game, record.game_at(0).unwrap());
}

#[test]
fn autoplay_waits_until_its_deadline() {
    let mut app = App::new_replay(record(), Duration::from_millis(70), false, false, Lang::En);
    app.on_tick();
    assert_eq!(app.replay().unwrap().position, 0);
    std::thread::sleep(Duration::from_millis(80));
    app.on_tick();
    assert_eq!(app.replay().unwrap().position, 1);
    assert!(app.placement.is_some());
}

#[test]
fn autoplay_finishes_an_empty_unfinished_record() {
    let empty = Record {
        size: BoardSize::default(),
        first: Side::Human,
        names: [Some("Alice".into()), Some("Bob".into())],
        moves: Vec::new(),
    };
    let mut app = App::new_replay(empty, Duration::ZERO, false, false, Lang::En);
    app.on_tick();
    assert_eq!(app.screen, Screen::GameOver);
    assert_eq!(app.message, "End of record");
}

#[test]
fn saving_with_s_writes_a_parseable_record() {
    let dir = std::path::PathBuf::from("target").join(format!("app-save-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let mut app = App::new();
    app.set_record_dir(&dir);
    app.start();
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('s'));

    let path = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
    let text = fs::read_to_string(path).unwrap();
    assert!(!text.contains("human ="), "{text}");
    assert!(!text.contains("cpu ="), "{text}");
    let saved = parse(&text).unwrap();
    assert_eq!(saved.size, BoardSize::default());
    assert_eq!(saved.moves, vec![0]);
    assert_eq!(saved.names, [None, None]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cpu_search_does_not_block_on_tick_and_stale_result_is_ignored() {
    let mut app = App::new();
    app.first = Side::Cpu;
    app.start();
    let frame = app.frame;
    let started = Instant::now();
    for _ in 0..20 {
        app.on_tick();
    }
    assert!(started.elapsed() < Duration::from_millis(50));
    assert_eq!(app.frame, frame + 20);
    assert!(app.cpu.is_some());

    press(&mut app, KeyCode::Char('t'));
    assert_eq!(app.screen, Screen::Title);
    std::thread::sleep(Duration::from_millis(1_050));
    app.on_tick();
    assert!(app.game.history.is_empty());
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn hint_and_evaluation_start_background_analysis() {
    let mut app = App::new();
    app.start();
    press(&mut app, KeyCode::Char('h'));
    assert_eq!(app.hint, Hint::Thinking);
    assert!(matches!(app.analysis, Analysis::Thinking { .. }));

    press(&mut app, KeyCode::Char('e'));
    assert!(app.show_evaluation);
    assert!(matches!(app.analysis, Analysis::Thinking { .. }));
}
