//! 画面遷移，入力，アニメーション，バックグラウンド探索の状態管理．

use std::cell::{Cell as StdCell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::ai::{self, Difficulty, Rng};
use crate::analysis::{ESTIMATE_DEPTH, TrailPoint, evaluation_trail};
use crate::game::{BoardSize, Cell, Disc, Evaluation, Game, Outcome, Side};
use crate::graphics::{GraphicsDetection, TerminalPixelSize, update_cell_pixels};
use crate::i18n::{Lang, Msg};
use crate::record::{Record, to_text};
use crate::search::{SearchLimits, SearchResult, best_moves, search};
use crate::ui::board_image::BoardImageCache;
use crate::ui::result_image::ResultImageCache;
use crate::ui::title_image::TitleImageCache;

const CPU_THINK: Duration = Duration::from_millis(650);
const CPU_SHOW: Duration = Duration::from_millis(450);
const ANALYSIS_TIME: Duration = Duration::from_millis(750);
const BOARD_PRESETS: [(usize, usize); 6] = [(7, 6), (6, 5), (5, 4), (8, 7), (9, 7), (10, 9)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    About,
    Playing,
    GameOver,
}

pub enum Mode {
    Normal,
    Replay(ReplayState),
}

pub struct ReplayState {
    pub record: Record,
    pub position: usize,
    pub paused: bool,
    pub interval: Duration,
    pub exit_on_end: bool,
    next_advance_at: Instant,
}

#[derive(Clone, Debug)]
pub struct Placement {
    pub cell: Cell,
    pub disc: Disc,
    pub by: Side,
    pub started: Instant,
    pub duration: Duration,
}

impl Placement {
    pub fn progress(&self) -> f32 {
        (self.started.elapsed().as_secs_f32() / self.duration.as_secs_f32()).min(1.0)
    }

    pub fn visible_row(&self, rows: usize) -> f32 {
        let start = rows as f32;
        start + (self.cell.row as f32 - start) * ease_in(self.progress())
    }
}

#[derive(Clone, Debug)]
pub struct CpuTurn {
    pub column: Option<usize>,
    pub started: Instant,
    pub showing: bool,
    shown_at: Option<Instant>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    None,
    Thinking,
    Moves { columns: Vec<usize>, evaluation: Evaluation },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Analysis {
    Idle,
    Thinking { job_id: u64, for_hint: bool },
    Ready(SearchResult),
}

/// 結果画面の評価の推移の帯（推定）の値．どの対局・どの側から見た値かを持つ．
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailData {
    pub size: BoardSize,
    pub first: Side,
    /// 着手列（列）．
    pub moves: Vec<usize>,
    /// どちらの側から見た値か．
    pub perspective: Side,
    pub points: Vec<TrailPoint>,
}

/// 結果画面の帯の状態．推定は別スレッドで求め，その間は «解析中…» を出す．
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResultTrail {
    /// まだ求めていない（終局していない，または位置が変わって捨てた）．
    Idle,
    /// 別スレッドで求めている．
    Solving,
    Ready(TrailData),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub glyph: char,
    pub color: (u8, u8, u8),
}

enum WorkerMessage {
    Cpu {
        generation: u64,
        column: Option<usize>,
    },
    Analysis {
        generation: u64,
        job_id: u64,
        for_hint: bool,
        result: SearchResult,
    },
    Trail {
        job: u64,
        trail: TrailData,
    },
}

pub struct App {
    pub lang: Lang,
    pub mode: Mode,
    pub screen: Screen,
    pub game: Game,
    pub difficulty: Difficulty,
    pub first: Side,
    pub cursor: usize,
    pub selected_number: Option<usize>,
    pub show_evaluation: bool,
    pub analysis: Analysis,
    pub hint: Hint,
    pub log: Vec<(Side, Disc, usize)>,
    pub message: String,
    pub placement: Option<Placement>,
    pub cpu: Option<CpuTurn>,
    pub particles: Vec<Particle>,
    pub frame: u64,
    pub game_over_at: Option<Instant>,
    pub stats: Stats,
    pub should_quit: bool,
    /// 端末画像方式の判定結果．画像を使えるときは盤とタイトルロゴを画像で描く．
    pub graphics: GraphicsDetection,
    /// 盤の画像と protocol のキャッシュ（描画は `&App` で行うので `RefCell`）．
    pub board_images: RefCell<BoardImageCache>,
    /// タイトルロゴの画像と protocol のキャッシュ．
    pub title_images: RefCell<TitleImageCache>,
    /// 結果画面の画像（最終局面の縮図と評価の推移の帯）と protocol のキャッシュ．
    pub result_images: RefCell<ResultImageCache>,
    /// この対局でヒントを求めた回数（通常の対局だけ）．
    pub hints_used: u32,
    /// 結果画面の帯の状態．
    pub result_trail: ResultTrail,
    trail_job: u64,
    trail_requests: StdCell<usize>,
    record_dir: PathBuf,
    rng: Rng,
    generation: u64,
    next_job_id: u64,
    worker_tx: Sender<WorkerMessage>,
    worker_rx: Receiver<WorkerMessage>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self::with_size(BoardSize::default())
    }

    pub fn with_size(size: BoardSize) -> Self {
        let (worker_tx, worker_rx) = mpsc::channel();
        Self {
            lang: Lang::default(),
            mode: Mode::Normal,
            screen: Screen::Title,
            game: Game::new(size, Side::Human),
            difficulty: Difficulty::Normal,
            first: Side::Human,
            cursor: size.cols / 2,
            selected_number: None,
            show_evaluation: false,
            analysis: Analysis::Idle,
            hint: Hint::None,
            log: Vec::new(),
            message: String::new(),
            placement: None,
            cpu: None,
            particles: Vec::new(),
            frame: 0,
            game_over_at: None,
            stats: Stats::default(),
            should_quit: false,
            graphics: GraphicsDetection::default(),
            board_images: RefCell::new(BoardImageCache::new()),
            title_images: RefCell::new(TitleImageCache::new()),
            result_images: RefCell::new(ResultImageCache::new()),
            hints_used: 0,
            result_trail: ResultTrail::Idle,
            trail_job: 0,
            trail_requests: StdCell::new(0),
            record_dir: PathBuf::from("."),
            rng: Rng::seeded(),
            generation: 0,
            next_job_id: 0,
            worker_tx,
            worker_rx,
        }
    }

    pub fn with_lang(mut self, lang: Lang) -> Self {
        self.lang = lang;
        self
    }

    pub fn new_replay(record: Record, interval: Duration, paused: bool, exit_on_end: bool, lang: Lang) -> Self {
        let game = record.game_at(0).expect("parsed record has an initial position");
        let mut app = Self::with_size(record.size).with_lang(lang);
        app.first = record.first;
        app.game = game;
        app.screen = Screen::Playing;
        app.message = Msg::RecordStart.text(lang).into();
        app.mode = Mode::Replay(ReplayState {
            record,
            position: 0,
            paused,
            interval,
            exit_on_end,
            next_advance_at: Instant::now() + interval,
        });
        app
    }

    pub fn set_record_dir(&mut self, directory: impl Into<PathBuf>) {
        self.record_dir = directory.into();
    }

    /// 起動時の画像方式の判定結果を受け取る．
    pub fn set_graphics_detection(&mut self, detection: GraphicsDetection) {
        self.graphics = detection;
        self.board_images.get_mut().clear();
        self.title_images.get_mut().clear();
        self.result_images.get_mut().clear();
    }

    /// 端末の大きさが変わったときに，1 セルの画素数を求め直す．
    pub fn update_graphics_cell_pixels(&mut self, size: TerminalPixelSize) {
        self.graphics.cell_pixels = update_cell_pixels(self.graphics.cell_pixels, size);
        // 端末の大きさか 1 セルの画素数が変わったので，盤とロゴの画像を作り直す．
        self.board_images.get_mut().clear();
        self.title_images.get_mut().clear();
        self.result_images.get_mut().clear();
    }

    pub fn replay(&self) -> Option<&ReplayState> {
        match &self.mode {
            Mode::Normal => None,
            Mode::Replay(replay) => Some(replay),
        }
    }

    fn replay_mut(&mut self) -> Option<&mut ReplayState> {
        match &mut self.mode {
            Mode::Normal => None,
            Mode::Replay(replay) => Some(replay),
        }
    }

    pub fn side_name(&self, side: Side) -> &str {
        match &self.mode {
            Mode::Normal => side.label(self.lang),
            Mode::Replay(replay) => replay.record.name(side, self.lang),
        }
    }

    pub fn human_disc(&self) -> Disc {
        self.game.disc_for(Side::Human)
    }

    pub fn human_can_act(&self) -> bool {
        matches!(self.mode, Mode::Normal)
            && self.screen == Screen::Playing
            && self.game.to_move == Side::Human
            && self.placement.is_none()
            && self.cpu.is_none()
            && self.game.outcome().is_none()
    }

    pub fn evaluation_result(&self) -> Option<&SearchResult> {
        match &self.analysis {
            Analysis::Ready(result) => Some(result),
            Analysis::Idle | Analysis::Thinking { .. } => None,
        }
    }

    /// 結果画面の帯を見る側．通常の対局は人間の側，リプレイは先手の側．
    pub fn trail_perspective(&self) -> Side {
        match &self.mode {
            Mode::Normal => Side::Human,
            Mode::Replay(replay) => replay.record.first,
        }
    }

    /// 結果画面の帯の推定を別スレッドで求め始める（終局時に 1 回）．結果は [`App::on_tick`] で受け取る．
    pub fn request_result_trail(&mut self) {
        self.trail_job = self.trail_job.wrapping_add(1);
        self.trail_requests.set(self.trail_requests.get() + 1);
        self.result_trail = ResultTrail::Solving;
        let job = self.trail_job;
        let size = self.game.size;
        let first = self.game.first;
        let moves = self.game.history.iter().map(|&(_, column)| column).collect::<Vec<_>>();
        let perspective = self.trail_perspective();
        let sender = self.worker_tx.clone();
        std::thread::spawn(move || {
            let points = evaluation_trail(size, first, &moves, perspective, ESTIMATE_DEPTH);
            let trail = TrailData {
                size,
                first,
                moves,
                perspective,
                points,
            };
            let _ = sender.send(WorkerMessage::Trail { job, trail });
        });
    }

    /// 帯の推定をこの場で求める（テストと画面の書き出し用．別スレッドを使わない）．
    #[doc(hidden)]
    pub fn compute_result_trail_now(&mut self) {
        self.trail_job = self.trail_job.wrapping_add(1);
        self.trail_requests.set(self.trail_requests.get() + 1);
        let moves = self.game.history.iter().map(|&(_, column)| column).collect::<Vec<_>>();
        let perspective = self.trail_perspective();
        let points = evaluation_trail(self.game.size, self.game.first, &moves, perspective, ESTIMATE_DEPTH);
        self.result_trail = ResultTrail::Ready(TrailData {
            size: self.game.size,
            first: self.game.first,
            moves,
            perspective,
            points,
        });
    }

    /// 別スレッドの推定が届くまで待つ（テスト用）．`timeout` までに届けば `true`．
    #[doc(hidden)]
    pub fn wait_for_result_trail(&mut self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            self.poll_workers();
            if matches!(self.result_trail, ResultTrail::Ready(_)) {
                return true;
            }
            if !matches!(self.result_trail, ResultTrail::Solving) || Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// 帯の推定を求め始めた回数（テスト用）．
    #[doc(hidden)]
    pub fn trail_request_count(&self) -> usize {
        self.trail_requests.get()
    }

    /// 求めている途中・求め終えた帯を捨てる（届いた古い計算の結果も受け取らない）．
    fn discard_result_trail(&mut self) {
        self.trail_job = self.trail_job.wrapping_add(1);
        self.result_trail = ResultTrail::Idle;
    }

    pub fn start(&mut self) {
        self.invalidate_jobs();
        self.mode = Mode::Normal;
        self.game = Game::new(self.game.size, self.first);
        self.cursor = self.game.size.cols / 2;
        self.selected_number = None;
        self.show_evaluation = false;
        self.hint = Hint::None;
        self.hints_used = 0;
        self.log.clear();
        self.placement = None;
        self.cpu = None;
        self.particles.clear();
        self.game_over_at = None;
        self.screen = Screen::Playing;
        self.update_message();
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c');
        if ctrl_c {
            self.should_quit = true;
            self.invalidate_jobs();
            return;
        }
        // About では `q` も戻るキー（終了しない）．ほかのキーは受け付けない．
        if self.screen == Screen::About {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('a') | KeyCode::Char('q')) {
                self.screen = Screen::Title;
            }
            return;
        }
        if key.code == KeyCode::Char('q') {
            self.should_quit = true;
            self.invalidate_jobs();
            return;
        }
        if matches!(self.mode, Mode::Replay(_)) {
            if key.code == KeyCode::Esc {
                self.should_quit = true;
                self.invalidate_jobs();
            } else {
                self.on_replay_key(key.code);
            }
            return;
        }
        match self.screen {
            Screen::Title => self.on_title_key(key.code),
            Screen::About => unreachable!("About input is handled before screen-specific input"),
            Screen::Playing => self.on_play_key(key.code),
            Screen::GameOver => match key.code {
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Char('n') => self.start(),
                KeyCode::Char('t') | KeyCode::Esc => self.go_to_title(),
                KeyCode::Char('s') => self.save_record(),
                _ => {}
            },
        }
    }

    fn on_title_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter | KeyCode::Char(' ') => self.start(),
            KeyCode::Char('d') => self.difficulty = self.difficulty.next(),
            KeyCode::Char('f') => self.first = self.first.other(),
            KeyCode::Char('l') => self.lang = self.lang.toggle(),
            KeyCode::Char('z') => self.cycle_size(),
            KeyCode::Char('a') => self.screen = Screen::About,
            _ => {}
        }
    }

    fn on_play_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('e') => {
                self.show_evaluation = !self.show_evaluation;
                if self.show_evaluation {
                    self.request_analysis(false);
                }
            }
            KeyCode::Char('s') => self.save_record(),
            KeyCode::Char('n') => self.start(),
            KeyCode::Char('t') | KeyCode::Esc => self.go_to_title(),
            _ if !self.human_can_act() => {}
            KeyCode::Left => self.move_cursor(-1),
            KeyCode::Right => self.move_cursor(1),
            KeyCode::Char(c @ '1'..='9') => self.select_number(usize::from(c as u8 - b'1')),
            KeyCode::Char('0') => self.select_number(9),
            KeyCode::Enter | KeyCode::Char(' ') => self.perform(self.cursor),
            KeyCode::Char('h') => {
                self.hints_used += 1;
                self.request_analysis(true);
            }
            _ => {}
        }
    }

    fn cycle_size(&mut self) {
        let current = (self.game.size.cols, self.game.size.rows);
        let next = BOARD_PRESETS
            .iter()
            .position(|&size| size == current)
            .map_or(0, |index| (index + 1) % BOARD_PRESETS.len());
        let (cols, rows) = BOARD_PRESETS[next];
        let size = BoardSize::new(cols, rows).expect("preset is valid");
        self.game = Game::new(size, self.first);
        self.cursor = cols / 2;
    }

    fn move_cursor(&mut self, delta: isize) {
        self.cursor = (self.cursor as isize + delta).rem_euclid(self.game.size.cols as isize) as usize;
        self.selected_number = None;
    }

    fn select_number(&mut self, column: usize) {
        if column >= self.game.size.cols {
            return;
        }
        if self.selected_number == Some(column) && self.cursor == column {
            self.perform(column);
        } else {
            self.cursor = column;
            self.selected_number = Some(column);
        }
    }

    fn request_analysis(&mut self, for_hint: bool) {
        if self.game.is_over() {
            return;
        }
        self.next_job_id = self.next_job_id.wrapping_add(1);
        let job_id = self.next_job_id;
        let generation = self.generation;
        let game = self.game.clone();
        let sender = self.worker_tx.clone();
        self.analysis = Analysis::Thinking { job_id, for_hint };
        self.hint = if for_hint { Hint::Thinking } else { Hint::None };
        std::thread::spawn(move || {
            let result = search(
                &game,
                SearchLimits {
                    max_depth: None,
                    time_limit: Some(ANALYSIS_TIME),
                },
            );
            let _ = sender.send(WorkerMessage::Analysis {
                generation,
                job_id,
                for_hint,
                result,
            });
        });
    }

    fn perform(&mut self, column: usize) {
        let Some(row) = self.game.landing_row(column) else {
            self.message = Msg::ColumnUnavailable.text(self.lang).into();
            return;
        };
        let by = self.game.to_move;
        let disc = self.game.disc_for(by);
        if self.game.play(column).is_err() {
            self.message = Msg::ColumnUnavailable.text(self.lang).into();
            return;
        }
        self.invalidate_jobs();
        self.log.push((by, disc, column));
        self.cursor = column;
        self.selected_number = None;
        self.hint = Hint::None;
        let distance = self.game.size.rows - row;
        self.placement = Some(Placement {
            cell: Cell::new(column, row),
            disc,
            by,
            started: Instant::now(),
            duration: Duration::from_millis(120 + distance as u64 * 48),
        });
        self.message = self.lang.placed(self.side_name(by), &crate::game::column_name(column));
    }

    fn update_message(&mut self) {
        self.message = match self.game.to_move {
            Side::Human => Msg::HumanTurn.text(self.lang).into(),
            Side::Cpu => Msg::CpuThinking.text(self.lang).into(),
        };
    }

    pub fn on_tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        self.poll_workers();
        self.update_particles();
        // 終局の画面で帯をまだ求めていなければ求め始める（終局時に求め始めるので，ふつうは通らない）．
        if self.screen == Screen::GameOver && self.result_trail == ResultTrail::Idle {
            self.request_result_trail();
        }

        if self.screen == Screen::GameOver
            && self.replay().is_some_and(|replay| replay.exit_on_end)
            && self.game.outcome().is_some()
            && self.game_over_at.is_some_and(|at| at.elapsed() >= Duration::from_secs(3))
        {
            self.should_quit = true;
        }
        if self.screen != Screen::Playing {
            return;
        }
        if matches!(self.mode, Mode::Replay(_)) {
            self.on_replay_tick();
            return;
        }
        if let Some(placement) = &self.placement {
            if placement.started.elapsed() >= placement.duration {
                self.placement = None;
                if self.game.outcome().is_some() {
                    self.finish_normal();
                } else {
                    self.update_message();
                }
            }
            return;
        }
        if self.game.to_move == Side::Cpu {
            if self.cpu.is_none() {
                self.spawn_cpu();
                return;
            }
            if let Some(turn) = &mut self.cpu
                && let Some(column) = turn.column
            {
                if !turn.showing && turn.started.elapsed() >= CPU_THINK {
                    turn.showing = true;
                    turn.shown_at = Some(Instant::now());
                    self.cursor = column;
                } else if turn.showing && turn.shown_at.is_some_and(|at| at.elapsed() >= CPU_SHOW) {
                    self.perform(column);
                }
            }
        }
    }

    fn spawn_cpu(&mut self) {
        let game = self.game.clone();
        let difficulty = self.difficulty;
        let generation = self.generation;
        let seed = self.rng.next_u64();
        let sender = self.worker_tx.clone();
        self.cpu = Some(CpuTurn {
            column: None,
            started: Instant::now(),
            showing: false,
            shown_at: None,
        });
        std::thread::spawn(move || {
            let column = ai::choose(&game, difficulty, &mut Rng::from_seed(seed));
            let _ = sender.send(WorkerMessage::Cpu { generation, column });
        });
    }

    fn poll_workers(&mut self) {
        while let Ok(message) = self.worker_rx.try_recv() {
            match message {
                WorkerMessage::Cpu { generation, column } if generation == self.generation => {
                    if let Some(turn) = &mut self.cpu {
                        turn.column = column;
                    }
                }
                WorkerMessage::Analysis {
                    generation,
                    job_id,
                    for_hint,
                    result,
                } if generation == self.generation && matches!(self.analysis, Analysis::Thinking { job_id: expected, .. } if expected == job_id) => {
                    if for_hint {
                        let columns = best_moves(&result);
                        self.hint = columns
                            .first()
                            .and_then(|&column| result.evaluations[column])
                            .map_or(Hint::None, |evaluation| Hint::Moves { columns, evaluation });
                    }
                    self.analysis = Analysis::Ready(result);
                }
                WorkerMessage::Trail { job, trail } if job == self.trail_job && self.result_trail == ResultTrail::Solving => {
                    self.result_trail = ResultTrail::Ready(trail);
                }
                _ => {}
            }
        }
    }

    fn invalidate_jobs(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.cpu = None;
        self.analysis = Analysis::Idle;
        self.discard_result_trail();
    }

    fn go_to_title(&mut self) {
        self.invalidate_jobs();
        self.placement = None;
        self.screen = Screen::Title;
    }

    fn finish_normal(&mut self) {
        if self.screen == Screen::GameOver {
            return;
        }
        let Some(outcome) = self.game.outcome() else {
            return;
        };
        self.screen = Screen::GameOver;
        self.game_over_at = Some(Instant::now());
        // 結果画面の帯の推定を終局時に一度だけ求め始める．
        self.request_result_trail();
        match outcome {
            Outcome::Win { side: Side::Human, .. } => {
                self.stats.wins += 1;
                self.message = Msg::HumanWins.text(self.lang).into();
                for _ in 0..120 {
                    self.spawn_confetti(-0.5);
                }
            }
            Outcome::Win { side: Side::Cpu, .. } => {
                self.stats.losses += 1;
                self.message = Msg::CpuWins.text(self.lang).into();
            }
            Outcome::Draw => {
                self.stats.draws += 1;
                self.message = Msg::Draw.text(self.lang).into();
            }
        }
    }

    fn on_replay_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char(' ') => {
                let now = Instant::now();
                if let Some(replay) = self.replay_mut() {
                    replay.paused = !replay.paused;
                    replay.next_advance_at = now + replay.interval;
                }
            }
            KeyCode::Right | KeyCode::Char('l') if self.placement.is_none() => self.replay_step_forward(),
            KeyCode::Left | KeyCode::Char('h') => {
                let position = self.replay().map_or(0, |state| state.position.saturating_sub(1));
                self.replay_go_to(position);
            }
            KeyCode::Home | KeyCode::Char('g') => self.replay_go_to(0),
            KeyCode::End | KeyCode::Char('G') => {
                let end = self.replay().map_or(0, |state| state.record.moves.len());
                self.replay_go_to(end);
            }
            KeyCode::Char('+') | KeyCode::Char('=') => self.change_replay_speed(true),
            KeyCode::Char('-') => self.change_replay_speed(false),
            KeyCode::Char('e') => {
                self.show_evaluation = !self.show_evaluation;
                if self.show_evaluation && !self.game.is_over() {
                    self.request_analysis(false);
                }
            }
            KeyCode::Char('t') => self.leave_replay_to_title(),
            _ => {}
        }
    }

    /// リプレイを抜けてタイトル画面へ移る．以後は通常の対局モードで，リプレイの状態は持ち越さない．
    fn leave_replay_to_title(&mut self) {
        // 探索・帯の推定を捨てる（届いた古い結果も受け取らない）．
        self.invalidate_jobs();
        self.mode = Mode::Normal;
        self.screen = Screen::Title;
        // 棋譜から持ち込んだ盤の大きさと先手は，通常の起動の既定に戻す（rs-nim と同じ）．
        let size = BoardSize::default();
        self.first = Side::Human;
        self.game = Game::new(size, self.first);
        self.cursor = size.cols / 2;
        self.selected_number = None;
        self.show_evaluation = false;
        self.hint = Hint::None;
        self.hints_used = 0;
        self.log.clear();
        self.placement = None;
        self.particles.clear();
        self.game_over_at = None;
        self.message.clear();
        self.result_images.get_mut().clear();
        self.board_images.get_mut().clear();
    }

    fn change_replay_speed(&mut self, faster: bool) {
        const STEP: Duration = Duration::from_millis(250);
        const MINIMUM: Duration = Duration::from_millis(100);
        let now = Instant::now();
        if let Some(replay) = self.replay_mut() {
            replay.interval = if faster {
                replay.interval.saturating_sub(STEP).max(MINIMUM)
            } else {
                replay.interval.saturating_add(STEP)
            };
            replay.next_advance_at = now + replay.interval;
        }
    }

    fn replay_step_forward(&mut self) {
        let Some((position, column)) = self
            .replay()
            .and_then(|state| state.record.moves.get(state.position).copied().map(|column| (state.position, column)))
        else {
            return;
        };
        self.perform(column);
        if let Some(replay) = self.replay_mut() {
            replay.position = position + 1;
        }
    }

    fn replay_go_to(&mut self, position: usize) {
        let Some((position, game, log, interval, at_end)) = self.replay().map(|state| {
            let position = position.min(state.record.moves.len());
            let game = state.record.game_at(position).expect("replay position is valid");
            let log = game.history.iter().map(|&(side, column)| (side, game.disc_for(side), column)).collect();
            (position, game, log, state.interval, position == state.record.moves.len())
        }) else {
            return;
        };
        self.invalidate_jobs();
        self.game = game;
        self.log = log;
        self.cursor = self.game.history.last().map_or(self.game.size.cols / 2, |&(_, column)| column);
        self.placement = None;
        self.hint = Hint::None;
        self.particles.clear();
        self.game_over_at = None;
        self.screen = Screen::Playing;
        if let Some(replay) = self.replay_mut() {
            replay.position = position;
            replay.next_advance_at = Instant::now() + interval;
        }
        if at_end {
            self.finish_replay();
        } else {
            self.message = self.lang.showing_move(position);
        }
    }

    fn on_replay_tick(&mut self) {
        if let Some(placement) = &self.placement {
            if placement.started.elapsed() < placement.duration {
                return;
            }
            self.placement = None;
            let Some((at_end, interval)) = self.replay().map(|state| (state.position == state.record.moves.len(), state.interval)) else {
                return;
            };
            if at_end {
                self.finish_replay();
            } else if let Some(replay) = self.replay_mut() {
                replay.next_advance_at = Instant::now() + interval;
            }
            return;
        }
        let due = self
            .replay()
            .is_some_and(|state| !state.paused && Instant::now() >= state.next_advance_at);
        if due {
            if self.replay().is_some_and(|state| state.position == state.record.moves.len()) {
                self.finish_replay();
            } else {
                self.replay_step_forward();
            }
        }
    }

    fn finish_replay(&mut self) {
        self.screen = Screen::GameOver;
        self.game_over_at = Some(Instant::now());
        self.cpu = None;
        self.placement = None;
        // 結果画面の帯の推定を一度だけ求め始める（位置を動かせば捨てて，最後の局面に戻ったときに求め直す）．
        self.request_result_trail();
        self.message = match self.game.outcome() {
            Some(Outcome::Win { side, .. }) => self.lang.winner(self.side_name(side)),
            Some(Outcome::Draw) => Msg::Draw.text(self.lang).into(),
            None => Msg::EndOfRecord.text(self.lang).into(),
        };
    }

    fn save_record(&mut self) {
        if !matches!(self.mode, Mode::Normal) {
            return;
        }
        let record = Record {
            size: self.game.size,
            first: self.first,
            names: [None, None],
            moves: self.game.history.iter().map(|&(_, column)| column).collect(),
        };
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        let path = self.record_dir.join(format!("c4-{seconds}.c4rec"));
        self.message = match std::fs::write(&path, to_text(&record)) {
            Ok(()) => self.lang.record_saved(&display_path(&path)),
            Err(error) => self.lang.record_save_failed(error),
        };
    }

    fn spawn_confetti(&mut self, min_y: f32) {
        const COLORS: [(u8, u8, u8); 5] = [(120, 200, 255), (110, 220, 160), (245, 176, 65), (165, 150, 255), (255, 88, 110)];
        const GLYPHS: [char; 6] = ['*', '+', 'o', 'x', '%', '#'];
        let color = COLORS[self.rng.range(0, COLORS.len() - 1)];
        let glyph = GLYPHS[self.rng.range(0, GLYPHS.len() - 1)];
        let x = self.rng.unit();
        let y = min_y * self.rng.unit();
        let vx = (self.rng.unit() - 0.5) * 0.008;
        let vy = 0.004 + self.rng.unit() * 0.01;
        self.particles.push(Particle { x, y, vx, vy, glyph, color });
    }

    fn spawn_rain(&mut self) {
        let x = self.rng.unit();
        let vy = 0.01 + self.rng.unit() * 0.01;
        let glyph = if self.rng.chance(50) { '.' } else { ':' };
        self.particles.push(Particle {
            x,
            y: -0.05,
            vx: 0.0,
            vy,
            glyph,
            color: (90, 105, 140),
        });
    }

    fn update_particles(&mut self) {
        if self.screen == Screen::GameOver
            && matches!(self.mode, Mode::Normal)
            && self.game_over_at.is_some_and(|at| at.elapsed() < Duration::from_secs(4))
        {
            match self.game.outcome() {
                Some(Outcome::Win { side: Side::Human, .. }) if self.particles.len() < 240 => {
                    for _ in 0..3 {
                        self.spawn_confetti(-0.05);
                    }
                }
                Some(Outcome::Win { side: Side::Cpu, .. }) if self.particles.len() < 120 => self.spawn_rain(),
                _ => {}
            }
        } else if matches!(self.screen, Screen::Title | Screen::About) {
            self.particles.clear();
        }
        for particle in &mut self.particles {
            particle.vy += 0.0004;
            particle.x += particle.vx;
            particle.y += particle.vy;
            particle.vx *= 0.99;
        }
        self.particles.retain(|particle| particle.y < 1.05 && (-0.1..1.1).contains(&particle.x));
    }
}

fn ease_in(progress: f32) -> f32 {
    progress * progress
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
