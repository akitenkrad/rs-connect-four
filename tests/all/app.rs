use std::fs;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rs_connect_four::ai::Difficulty;
use rs_connect_four::app::{Analysis, App, Hint, Mode, ResultTrail, Screen};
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

/// 5×4・CPU 先手の棋譜（通常の起動の既定と違う盤の大きさ・先手）．
fn small_cpu_first_record() -> Record {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records/small-board.c4rec");
    let record = parse(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(record.size, BoardSize::new(5, 4).unwrap());
    assert_eq!(record.first, Side::Cpu);
    record
}

/// リプレイが通常の対局モードに戻ってタイトルにいること，リプレイの状態が残っていないこと．
fn assert_left_replay_for_title(app: &App) {
    assert!(matches!(app.mode, Mode::Normal));
    assert!(app.replay().is_none());
    assert_eq!(app.screen, Screen::Title);
    assert!(!app.should_quit);
    assert!(app.placement.is_none(), "no falling disc is carried over");
    assert!(app.cpu.is_none());
    assert!(app.particles.is_empty());
    assert!(app.log.is_empty());
    assert!(app.game_over_at.is_none());
    assert_eq!(app.result_trail, ResultTrail::Idle, "the result band is not carried over");
    assert!(app.result_images.borrow().is_empty(), "the result images are dropped");
    assert_eq!(app.game.size, BoardSize::default(), "the record's board size is not carried over");
    assert_eq!(app.first, Side::Human, "the record's first player is not carried over");
    assert!(app.game.history.is_empty());
}

/// タイトルの設定キーが効き，Enter で普通の対局（既定の盤・人間が先手）が始まること．
fn assert_title_starts_normal_game(app: &mut App) {
    let difficulty = app.difficulty;
    press(app, KeyCode::Char('d'));
    assert_ne!(app.difficulty, difficulty, "title keys work after leaving the replay");
    press(app, KeyCode::Char('d'));
    press(app, KeyCode::Char('d'));
    press(app, KeyCode::Enter);
    assert!(matches!(app.mode, Mode::Normal));
    assert_eq!(app.screen, Screen::Playing);
    assert_eq!(app.game.size, BoardSize::default());
    assert_eq!(app.game.first, Side::Human);
    assert_eq!(app.game.to_move, Side::Human);
    assert!(app.game.history.is_empty());
    assert!(app.human_can_act());
    assert_eq!(app.trail_perspective(), Side::Human);
    // 普通の対局として指せる．
    press(app, KeyCode::Enter);
    assert_eq!(app.game.history.len(), 1);
}

#[test]
fn t_in_the_middle_of_a_replay_returns_to_title_in_normal_mode() {
    let mut app = App::new_replay(small_cpu_first_record(), Duration::from_millis(1_500), true, false, Lang::Ja);
    press(&mut app, KeyCode::Right);
    assert!(app.placement.is_some(), "the drop animation is running");
    assert_eq!(app.screen, Screen::Playing);

    press(&mut app, KeyCode::Char('t'));

    assert_left_replay_for_title(&app);
    assert_title_starts_normal_game(&mut app);
}

#[test]
fn t_on_the_replay_result_returns_to_title_in_normal_mode() {
    let mut app = App::new_replay(small_cpu_first_record(), Duration::from_millis(1_500), true, false, Lang::En);
    press(&mut app, KeyCode::End);
    assert_eq!(app.screen, Screen::GameOver);
    assert_eq!(app.result_trail, ResultTrail::Solving, "the result started its estimate");

    press(&mut app, KeyCode::Char('t'));
    assert_left_replay_for_title(&app);
    // 抜けた後に古い計算の結果が届いても受け取らない．
    std::thread::sleep(Duration::from_millis(200));
    app.on_tick();
    assert_eq!(app.result_trail, ResultTrail::Idle);

    assert_title_starts_normal_game(&mut app);
}

#[test]
fn t_after_the_estimate_arrived_drops_it() {
    let mut app = App::new_replay(small_cpu_first_record(), Duration::from_millis(1_500), true, false, Lang::En);
    press(&mut app, KeyCode::End);
    assert!(app.wait_for_result_trail(Duration::from_secs(30)));
    press(&mut app, KeyCode::Char('t'));
    assert_left_replay_for_title(&app);
}

#[test]
fn esc_and_q_still_quit_the_replay() {
    for quit in [KeyCode::Esc, KeyCode::Char('q')] {
        for end in [false, true] {
            let mut app = App::new_replay(record(), Duration::from_millis(1_500), true, false, Lang::En);
            if end {
                press(&mut app, KeyCode::End);
            }
            press(&mut app, quit);
            assert!(app.should_quit, "{quit:?} end={end}");
        }
    }
}

#[test]
fn g_and_capital_g_and_home_end_still_move_the_replay() {
    let record = record();
    let mut app = App::new_replay(record.clone(), Duration::from_millis(1_500), true, false, Lang::En);
    press(&mut app, KeyCode::Char('G'));
    assert_eq!(app.screen, Screen::GameOver);
    press(&mut app, KeyCode::Char('g'));
    assert_eq!(app.replay().unwrap().position, 0);
    press(&mut app, KeyCode::End);
    assert_eq!(app.replay().unwrap().position, record.moves.len());
    press(&mut app, KeyCode::Home);
    assert_eq!(app.replay().unwrap().position, 0);
}

#[test]
fn the_estimate_runs_in_the_background_and_stale_results_are_dropped() {
    let record = record();
    let mut app = App::new_replay(record.clone(), Duration::from_millis(1_500), true, false, Lang::En);
    press(&mut app, KeyCode::End);
    assert_eq!(app.result_trail, ResultTrail::Solving);
    assert_eq!(app.trail_request_count(), 1);

    // 位置を動かすと捨てる．届いた古い結果も受け取らない．
    press(&mut app, KeyCode::Left);
    assert_eq!(app.result_trail, ResultTrail::Idle);
    // 古い計算（15 手・7×6．debug でも 1 秒かからない）が終わって結果を送るまで待つ．
    std::thread::sleep(Duration::from_millis(1_000));
    app.on_tick();
    assert_eq!(app.result_trail, ResultTrail::Idle, "the stale estimate was dropped");

    // 最後の局面に戻ると求め直し，届いた値は今の対局のもの．
    press(&mut app, KeyCode::End);
    assert_eq!(app.result_trail, ResultTrail::Solving);
    assert!(app.wait_for_result_trail(Duration::from_secs(30)));
    let ResultTrail::Ready(trail) = &app.result_trail else {
        unreachable!();
    };
    assert_eq!(trail.moves, record.moves);
    assert_eq!(trail.perspective, Side::Human, "replays are seen from the first player");
    assert_eq!(trail.points.len(), record.moves.len());
    // 届いた後は求め直さない（毎フレームは計算しない）．
    let requests = app.trail_request_count();
    for _ in 0..5 {
        app.on_tick();
    }
    assert_eq!(app.trail_request_count(), requests);

    // 新しい対局を始めても古い結果は届かない（通常の対局は人間の側から見る）．
    let mut normal = App::new();
    normal.start();
    for column in [0, 1, 0, 1, 0, 1, 0] {
        normal.game.play(column).unwrap();
    }
    normal.screen = Screen::GameOver;
    normal.on_tick();
    assert_eq!(normal.result_trail, ResultTrail::Solving);
    press(&mut normal, KeyCode::Enter);
    assert_eq!(normal.screen, Screen::Playing);
    std::thread::sleep(Duration::from_millis(200));
    normal.on_tick();
    assert_eq!(normal.result_trail, ResultTrail::Idle);
}

#[test]
fn hint_requests_are_counted_per_game() {
    let mut app = App::new();
    app.start();
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Char('h'));
    assert_eq!(app.hints_used, 2);
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.hints_used, 0);
}
