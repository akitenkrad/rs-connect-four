//! 画面とテキスト出力に用いる日本語・英語の文言．

use std::fmt::Display;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Ja,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Ja,
            Self::Ja => Self::En,
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        if value.eq_ignore_ascii_case("en") {
            Some(Self::En)
        } else if value.eq_ignore_ascii_case("ja") {
            Some(Self::Ja)
        } else {
            None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ja => "日本語",
        }
    }

    pub fn default_human_name(self) -> &'static str {
        match self {
            Self::En => "You",
            Self::Ja => "あなた",
        }
    }

    pub fn default_cpu_name(self) -> &'static str {
        "CPU"
    }

    pub fn placed(self, name: &str, column: &str) -> String {
        match self {
            Self::En => format!("{name} dropped in column {column}"),
            Self::Ja => format!("{name} が {column} 列に置きました"),
        }
    }

    pub fn showing_move(self, position: usize) -> String {
        match self {
            Self::En => format!("Showing move {position}"),
            Self::Ja => format!("{position} 手目を表示しています"),
        }
    }

    pub fn winner(self, name: &str) -> String {
        match self {
            Self::En => format!("{name} wins"),
            Self::Ja => format!("{name} の勝ち"),
        }
    }

    pub fn record_saved(self, path: &str) -> String {
        match self {
            Self::En => format!("Record saved: {path}"),
            Self::Ja => format!("棋譜を保存しました: {path}"),
        }
    }

    pub fn record_save_failed(self, error: impl Display) -> String {
        match self {
            Self::En => format!("Failed to save record: {error}"),
            Self::Ja => format!("棋譜の保存に失敗しました: {error}"),
        }
    }

    pub fn resize(self, min_width: u16, min_height: u16, width: u16, height: u16) -> String {
        match self {
            Self::En => format!("Resize the terminal to at least {min_width}x{min_height} (currently {width}x{height})"),
            Self::Ja => format!("端末を {min_width}x{min_height} 以上に広げてください (現在 {width}x{height})"),
        }
    }

    pub fn replay_progress(self, position: usize, total: usize) -> String {
        match self {
            Self::En => format!("Move {position}/{total}"),
            Self::Ja => format!("手数 {position}/{total}"),
        }
    }

    pub fn turn(self, name: &str, disc: &str) -> String {
        match self {
            Self::En if name == self.default_human_name() => format!("Your turn {disc}"),
            Self::En => format!("{name}'s turn {disc}"),
            Self::Ja => format!("{name}の番 {disc}"),
        }
    }

    pub fn stats(self, wins: u32, losses: u32, draws: u32) -> String {
        match self {
            Self::En => format!(" Wins {wins} Losses {losses} Draws {draws}"),
            Self::Ja => format!(" 勝 {wins}  敗 {losses}  分 {draws}"),
        }
    }

    pub fn evaluation(self, result: Msg, turns: u16) -> String {
        format!("{} {turns}", result.text(self))
    }

    pub fn moves_count(self, count: usize) -> String {
        match self {
            Self::En => format!("Moves {count}"),
            Self::Ja => format!("手数 {count}"),
        }
    }

    pub fn move_line(self, index: usize, name: &str, disc: &str, column: &str) -> String {
        match self {
            Self::En => format!("Move {index}: {name} {disc} {column}"),
            Self::Ja => format!("手数 {index}: {name} {disc} {column}"),
        }
    }

    pub fn winner_line(self, name: &str) -> String {
        match self {
            Self::En => format!("Winner: {name}"),
            Self::Ja => format!("勝者: {name}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    TitleSubtitle,
    StartGame,
    Difficulty,
    First,
    BoardSize,
    Language,
    Quit,
    Settings,
    StartPrompt,
    Red,
    Yellow,
    Easy,
    Normal,
    Strong,
    RecordStart,
    ColumnUnavailable,
    HumanTurn,
    CpuThinking,
    HumanWins,
    CpuWins,
    Draw,
    EndOfRecord,
    ResultDraw,
    EndUnfinished,
    Paused,
    Playing,
    Finished,
    Speed,
    Turn,
    Board,
    Hint,
    HintThinking,
    HighlightWinning,
    CannotAvoidLoss,
    PromisingColumn,
    SearchTimedOut,
    Status,
    SessionScore,
    MoveLog,
    PlayPause,
    PreviousNext,
    BeginningEnd,
    Evaluation,
    NewGame,
    Save,
    Title,
    ArrowKeys,
    ColumnSelect,
    Drop,
    New,
    Back,
    End,
    EvalWin,
    EvalLoss,
}

impl Msg {
    pub const ALL: [Self; 54] = [
        Self::TitleSubtitle,
        Self::StartGame,
        Self::Difficulty,
        Self::First,
        Self::BoardSize,
        Self::Language,
        Self::Quit,
        Self::Settings,
        Self::StartPrompt,
        Self::Red,
        Self::Yellow,
        Self::Easy,
        Self::Normal,
        Self::Strong,
        Self::RecordStart,
        Self::ColumnUnavailable,
        Self::HumanTurn,
        Self::CpuThinking,
        Self::HumanWins,
        Self::CpuWins,
        Self::Draw,
        Self::EndOfRecord,
        Self::ResultDraw,
        Self::EndUnfinished,
        Self::Paused,
        Self::Playing,
        Self::Finished,
        Self::Speed,
        Self::Turn,
        Self::Board,
        Self::Hint,
        Self::HintThinking,
        Self::HighlightWinning,
        Self::CannotAvoidLoss,
        Self::PromisingColumn,
        Self::SearchTimedOut,
        Self::Status,
        Self::SessionScore,
        Self::MoveLog,
        Self::PlayPause,
        Self::PreviousNext,
        Self::BeginningEnd,
        Self::Evaluation,
        Self::NewGame,
        Self::Save,
        Self::Title,
        Self::ArrowKeys,
        Self::ColumnSelect,
        Self::Drop,
        Self::New,
        Self::Back,
        Self::End,
        Self::EvalWin,
        Self::EvalLoss,
    ];

    pub fn text(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::TitleSubtitle, Lang::En) => "Connect Four — any board size, analysis and record replay",
            (Self::TitleSubtitle, Lang::Ja) => "ターミナル四目並べ — 可変盤・解析・棋譜再生",
            (Self::StartGame, Lang::En) => "Start game",
            (Self::StartGame, Lang::Ja) => "ゲーム開始",
            (Self::Difficulty, Lang::En) => "Difficulty",
            (Self::Difficulty, Lang::Ja) => "難易度",
            (Self::First, Lang::En) => "First player",
            (Self::First, Lang::Ja) => "先手",
            (Self::BoardSize, Lang::En) => "Board size",
            (Self::BoardSize, Lang::Ja) => "盤サイズ",
            (Self::Language, Lang::En) => "Language",
            (Self::Language, Lang::Ja) => "言語",
            (Self::Quit, Lang::En) => "Quit",
            (Self::Quit, Lang::Ja) => "終了",
            (Self::Settings, Lang::En) => "Settings",
            (Self::Settings, Lang::Ja) => "設定",
            (Self::StartPrompt, Lang::En) => "Press Enter / Space to start",
            (Self::StartPrompt, Lang::Ja) => "Enter / Space で開始",
            (Self::Red, Lang::En) => "Red",
            (Self::Red, Lang::Ja) => "赤",
            (Self::Yellow, Lang::En) => "Yellow",
            (Self::Yellow, Lang::Ja) => "黄",
            (Self::Easy, Lang::En) => "Easy",
            (Self::Easy, Lang::Ja) => "やさしい",
            (Self::Normal, Lang::En) => "Normal",
            (Self::Normal, Lang::Ja) => "ふつう",
            (Self::Strong, Lang::En) => "Strong",
            (Self::Strong, Lang::Ja) => "つよい",
            (Self::RecordStart, Lang::En) => "Start of record",
            (Self::RecordStart, Lang::Ja) => "棋譜の先頭です",
            (Self::ColumnUnavailable, Lang::En) => "You cannot drop in that column",
            (Self::ColumnUnavailable, Lang::Ja) => "その列には置けません",
            (Self::HumanTurn, Lang::En) => "Your turn — choose column",
            (Self::HumanTurn, Lang::Ja) => "あなたの番です．列を選んで Enter",
            (Self::CpuThinking, Lang::En) => "CPU is thinking",
            (Self::CpuThinking, Lang::Ja) => "CPU が考えています",
            (Self::HumanWins, Lang::En) => "You win!",
            (Self::HumanWins, Lang::Ja) => "あなたの勝ち！",
            (Self::CpuWins, Lang::En) => "CPU wins",
            (Self::CpuWins, Lang::Ja) => "CPU の勝ち",
            (Self::Draw, Lang::En) => "Draw",
            (Self::Draw, Lang::Ja) => "引き分け",
            (Self::EndOfRecord, Lang::En) => "End of record",
            (Self::EndOfRecord, Lang::Ja) => "棋譜の終わり",
            (Self::ResultDraw, Lang::En) => "Result: draw",
            (Self::ResultDraw, Lang::Ja) => "結果: 引き分け",
            (Self::EndUnfinished, Lang::En) => "End of record (unfinished)",
            (Self::EndUnfinished, Lang::Ja) => "棋譜終了（未終局）",
            (Self::Paused, Lang::En) => "Paused",
            (Self::Paused, Lang::Ja) => "一時停止",
            (Self::Playing, Lang::En) => "Playing",
            (Self::Playing, Lang::Ja) => "再生中",
            (Self::Finished, Lang::En) => "Finished",
            (Self::Finished, Lang::Ja) => "再生終了",
            (Self::Speed, Lang::En) => "Speed",
            (Self::Speed, Lang::Ja) => "速度",
            (Self::Turn, Lang::En) => "Turn",
            (Self::Turn, Lang::Ja) => "手番",
            (Self::Board, Lang::En) => "Board",
            (Self::Board, Lang::Ja) => "盤",
            (Self::Hint, Lang::En) => "Hint",
            (Self::Hint, Lang::Ja) => "ヒント",
            (Self::HintThinking, Lang::En) => "Calculating hint…",
            (Self::HintThinking, Lang::Ja) => "ヒントを計算中…",
            (Self::HighlightWinning, Lang::En) => "Winning columns marked",
            (Self::HighlightWinning, Lang::Ja) => "勝てる列を強調しています",
            (Self::CannotAvoidLoss, Lang::En) => "A loss cannot be avoided",
            (Self::CannotAvoidLoss, Lang::Ja) => "負けを避けられません",
            (Self::PromisingColumn, Lang::En) => "Promising columns marked",
            (Self::PromisingColumn, Lang::Ja) => "有望な列を強調しています",
            (Self::SearchTimedOut, Lang::En) => "Search timed out",
            (Self::SearchTimedOut, Lang::Ja) => "時間内に読み切れませんでした",
            (Self::Status, Lang::En) => "Status",
            (Self::Status, Lang::Ja) => "状態",
            (Self::SessionScore, Lang::En) => "Session score",
            (Self::SessionScore, Lang::Ja) => "セッション戦績",
            (Self::MoveLog, Lang::En) => "Move log",
            (Self::MoveLog, Lang::Ja) => "着手ログ",
            (Self::PlayPause, Lang::En) => "Play/Pause",
            (Self::PlayPause, Lang::Ja) => "再生/停止",
            (Self::PreviousNext, Lang::En) => "Previous/Next",
            (Self::PreviousNext, Lang::Ja) => "前後",
            (Self::BeginningEnd, Lang::En) => "Beginning/End",
            (Self::BeginningEnd, Lang::Ja) => "先頭/末尾",
            (Self::Evaluation, Lang::En) => "Evaluation",
            (Self::Evaluation, Lang::Ja) => "評価",
            (Self::NewGame, Lang::En) => "New game",
            (Self::NewGame, Lang::Ja) => "新しい対局",
            (Self::Save, Lang::En) => "Save",
            (Self::Save, Lang::Ja) => "保存",
            (Self::Title, Lang::En) => "Title",
            (Self::Title, Lang::Ja) => "タイトル",
            (Self::ArrowKeys, Lang::En) => "Arrows/1-0",
            (Self::ArrowKeys, Lang::Ja) => "矢印/1-0",
            (Self::ColumnSelect, Lang::En) => "Select column",
            (Self::ColumnSelect, Lang::Ja) => "列選択",
            (Self::Drop, Lang::En) => "Drop",
            (Self::Drop, Lang::Ja) => "落とす",
            (Self::New, Lang::En) => "New",
            (Self::New, Lang::Ja) => "新規",
            (Self::Back, Lang::En) => "Back",
            (Self::Back, Lang::Ja) => "戻る",
            (Self::End, Lang::En) => "Exit",
            (Self::End, Lang::Ja) => "終了",
            (Self::EvalWin, Lang::En) => "Win",
            (Self::EvalWin, Lang::Ja) => "勝",
            (Self::EvalLoss, Lang::En) => "Loss",
            (Self::EvalLoss, Lang::Ja) => "負",
        }
    }
}
