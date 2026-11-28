//! 画面とテキスト出力に用いる日本語・英語の文言．

use std::fmt::Display;

use crate::graphics::GraphicsReason;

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

    /// 結果のカードのセッション戦績（短い形）．
    pub fn compact_stats(self, wins: u32, losses: u32, draws: u32) -> String {
        match self {
            Self::En => format!("W{wins} L{losses} D{draws}"),
            Self::Ja => format!("{wins}勝 {losses}敗 {draws}分"),
        }
    }

    /// 結果のカードのヒントを使った回数．
    pub fn hints_used(self, count: u32) -> String {
        match self {
            Self::En => format!("{} {count}", Msg::HintsUsed.text(self)),
            Self::Ja => format!("{} {count} 回", Msg::HintsUsed.text(self)),
        }
    }

    /// 結果のカードの盤の大きさ．
    pub fn board_card(self, cols: usize, rows: usize) -> String {
        format!("{} {cols}×{rows}", Msg::Board.text(self))
    }

    /// 結果のカードの難しさ．
    pub fn difficulty_card(self, label: &str) -> String {
        format!("{} {label}", Msg::Difficulty.text(self))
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
    About,
    AboutDescription,
    AboutRules,
    AboutRuleDrop,
    AboutRuleWin,
    AboutEvaluation,
    AboutEvalProved,
    AboutEvalScore,
    AboutEvalPending,
    AboutDifficulty,
    AboutEasy,
    AboutNormal,
    AboutStrong,
    AboutCommon,
    AboutControls,
    AboutControlPlay,
    AboutControlGame,
    AboutControlTitle,
    AboutVersion,
    AboutRepository,
    AboutBack,
    GraphicsDisabled,
    GraphicsNotTerminal,
    GraphicsMultiplexerAuto,
    GraphicsDetected,
    GraphicsExplicit,
    GraphicsExplicitWindowSize,
    GraphicsNoImageProtocol,
    GraphicsQueryUnavailable,
    GraphicsMissingCellSize,
    GraphicsModeLabel,
    GraphicsCellPixelsLabel,
    GraphicsReasonLabel,
    Yes,
    No,
    GraphicsDemoHint,
    GraphicsUnavailable,
    BackOne,
    Beginning,
    Analyzing,
    Estimate,
    Ahead,
    Even,
    Behind,
    Blunder,
    Blunders,
    HintsUsed,
}

impl Msg {
    pub const ALL: [Self; 101] = [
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
        Self::About,
        Self::AboutDescription,
        Self::AboutRules,
        Self::AboutRuleDrop,
        Self::AboutRuleWin,
        Self::AboutEvaluation,
        Self::AboutEvalProved,
        Self::AboutEvalScore,
        Self::AboutEvalPending,
        Self::AboutDifficulty,
        Self::AboutEasy,
        Self::AboutNormal,
        Self::AboutStrong,
        Self::AboutCommon,
        Self::AboutControls,
        Self::AboutControlPlay,
        Self::AboutControlGame,
        Self::AboutControlTitle,
        Self::AboutVersion,
        Self::AboutRepository,
        Self::AboutBack,
        Self::GraphicsDisabled,
        Self::GraphicsNotTerminal,
        Self::GraphicsMultiplexerAuto,
        Self::GraphicsDetected,
        Self::GraphicsExplicit,
        Self::GraphicsExplicitWindowSize,
        Self::GraphicsNoImageProtocol,
        Self::GraphicsQueryUnavailable,
        Self::GraphicsMissingCellSize,
        Self::GraphicsModeLabel,
        Self::GraphicsCellPixelsLabel,
        Self::GraphicsReasonLabel,
        Self::Yes,
        Self::No,
        Self::GraphicsDemoHint,
        Self::GraphicsUnavailable,
        Self::BackOne,
        Self::Beginning,
        Self::Analyzing,
        Self::Estimate,
        Self::Ahead,
        Self::Even,
        Self::Behind,
        Self::Blunder,
        Self::Blunders,
        Self::HintsUsed,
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
            (Self::About, Lang::En) => "About",
            (Self::About, Lang::Ja) => "このゲームについて",
            (Self::AboutDescription, Lang::En) => "Connect Four in your terminal: drop discs, read the search, replay records.",
            (Self::AboutDescription, Lang::Ja) => "ターミナルで遊ぶ四目並べ．探索の評価を見ながら対局し，棋譜を再生できます．",
            (Self::AboutRules, Lang::En) => "Rules",
            (Self::AboutRules, Lang::Ja) => "ルール",
            (Self::AboutRuleDrop, Lang::En) => "Pick a column and your disc falls to its lowest empty cell. Red moves first.",
            (Self::AboutRuleDrop, Lang::Ja) => "列を選ぶと，円盤がその列のいちばん下の空きに落ちます．先手は赤です．",
            (Self::AboutRuleWin, Lang::En) => "Four in a row across, up or diagonally wins. A full board is a draw.",
            (Self::AboutRuleWin, Lang::Ja) => "縦・横・斜めに 4 つ並べた方が勝ち．盤が埋まれば引き分けです．",
            (Self::AboutEvaluation, Lang::En) => "Column evaluations (e): the value of each drop for the player to move",
            (Self::AboutEvaluation, Lang::Ja) => "列ごとの評価 (e): 手番側がその列に落としたときの値",
            (Self::AboutEvalProved, Lang::En) => "Win n / Loss n: proved result; the game ends in n moves, counting this one.",
            (Self::AboutEvalProved, Lang::Ja) => "勝 n / 負 n: 読み切った結果．この手を含めて n 手で終局します．",
            (Self::AboutEvalScore, Lang::En) => "+n / -n: a heuristic score (higher is better); a fully read draw shows +0.",
            (Self::AboutEvalScore, Lang::Ja) => "+n / -n: 読み切れないときの目安 (大きいほど有利)．読み切った引き分けは +0．",
            (Self::AboutEvalPending, Lang::En) => "…: still searching.  ?: no value in time.  A full column shows nothing.",
            (Self::AboutEvalPending, Lang::Ja) => "…: 探索中．?: 時間内に値が出なかった列．埋まった列には出ません．",
            (Self::AboutDifficulty, Lang::En) => "Difficulty",
            (Self::AboutDifficulty, Lang::Ja) => "難しさ",
            (Self::AboutEasy, Lang::En) => "Easy: searches 2 moves ahead and drops in a random column 40% of the time.",
            (Self::AboutEasy, Lang::Ja) => "やさしい: 2 手先まで読み，40% の確率ででたらめな列に落とします．",
            (Self::AboutNormal, Lang::En) => "Normal: searches up to 6 moves ahead, spending at most 300 ms per move.",
            (Self::AboutNormal, Lang::Ja) => "ふつう: 1 手あたり 300 ms まで，最大 6 手先まで読みます．",
            (Self::AboutStrong, Lang::En) => "Strong: deepens the search with no depth limit for up to 1 second per move.",
            (Self::AboutStrong, Lang::Ja) => "つよい: 深さの上限なしで，1 手あたり 1 秒まで読みを深めます．",
            (Self::AboutCommon, Lang::En) => "Every level takes a winning drop; Easy blocks only about half the threats.",
            (Self::AboutCommon, Lang::Ja) => "どの難しさも勝てる手は必ず打ちます．やさしいは防ぐ手を半分ほど見逃します．",
            (Self::AboutControls, Lang::En) => "Controls",
            (Self::AboutControls, Lang::Ja) => "操作",
            (Self::AboutControlPlay, Lang::En) => "←→ / 1-0 column   Enter drop   h hint   e evaluations   s save record",
            (Self::AboutControlPlay, Lang::Ja) => "←→ / 1-0 列   Enter 落とす   h ヒント   e 評価   s 棋譜を保存",
            (Self::AboutControlGame, Lang::En) => "n new game   t / Esc title   q quit",
            (Self::AboutControlGame, Lang::Ja) => "n 新しい対局   t / Esc タイトルへ   q 終了",
            (Self::AboutControlTitle, Lang::En) => "Title: d difficulty  f first  z board size  l language  a About",
            (Self::AboutControlTitle, Lang::Ja) => "タイトル: d 難易度  f 先手  z 盤サイズ  l 言語  a このゲームについて",
            (Self::AboutVersion, Lang::En) => "Version",
            (Self::AboutVersion, Lang::Ja) => "バージョン",
            (Self::AboutRepository, Lang::En) => "Repository",
            (Self::AboutRepository, Lang::Ja) => "リポジトリ",
            (Self::AboutBack, Lang::En) => "Esc / a / q: back to the title",
            (Self::AboutBack, Lang::Ja) => "Esc / a / q: タイトルへ戻る",
            (Self::GraphicsDisabled, Lang::En) => "image output is switched off by --graphics off",
            (Self::GraphicsDisabled, Lang::Ja) => "--graphics off で画像の出力を止めています",
            (Self::GraphicsNotTerminal, Lang::En) => "standard input or output is not connected to a terminal",
            (Self::GraphicsNotTerminal, Lang::Ja) => "標準入力または標準出力が端末につながっていません",
            (Self::GraphicsMultiplexerAuto, Lang::En) => "auto shows no images under tmux or screen; name a protocol with --graphics",
            (Self::GraphicsMultiplexerAuto, Lang::Ja) => "tmux や screen の中では auto で画像を出しません．--graphics で方式を指定してください",
            (Self::GraphicsDetected, Lang::En) => "found by querying the terminal:",
            (Self::GraphicsDetected, Lang::Ja) => "端末への問い合わせで判定:",
            (Self::GraphicsExplicit, Lang::En) => "selected with --graphics",
            (Self::GraphicsExplicit, Lang::Ja) => "を --graphics で選んでいます",
            (Self::GraphicsExplicitWindowSize, Lang::En) => "the selected protocol uses a cell size worked out from the window size",
            (Self::GraphicsExplicitWindowSize, Lang::Ja) => "選んだ方式で，ウィンドウの大きさから割り出した 1 セルの画素数を使います",
            (Self::GraphicsNoImageProtocol, Lang::En) => "the terminal replied, but it offers no image protocol",
            (Self::GraphicsNoImageProtocol, Lang::Ja) => "端末から応答はありましたが，画像方式には対応していません",
            (Self::GraphicsQueryUnavailable, Lang::En) => "the terminal gave no reply to the image capability query",
            (Self::GraphicsQueryUnavailable, Lang::Ja) => "画像機能の問い合わせに端末が答えませんでした",
            (Self::GraphicsMissingCellSize, Lang::En) => "the cell size in pixels could not be determined",
            (Self::GraphicsMissingCellSize, Lang::Ja) => "1 セルの画素数を求められませんでした",
            (Self::GraphicsModeLabel, Lang::En) => "Protocol",
            (Self::GraphicsModeLabel, Lang::Ja) => "方式",
            (Self::GraphicsCellPixelsLabel, Lang::En) => "Cell size",
            (Self::GraphicsCellPixelsLabel, Lang::Ja) => "セルの画素数",
            (Self::GraphicsReasonLabel, Lang::En) => "Reason",
            (Self::GraphicsReasonLabel, Lang::Ja) => "理由",
            (Self::Yes, Lang::En) => "yes",
            (Self::Yes, Lang::Ja) => "あり",
            (Self::No, Lang::En) => "no",
            (Self::No, Lang::Ja) => "なし",
            (Self::GraphicsDemoHint, Lang::En) => "Press any key to return",
            (Self::GraphicsDemoHint, Lang::Ja) => "何かキーを押すと戻ります",
            (Self::GraphicsUnavailable, Lang::En) => "Images are not shown",
            (Self::GraphicsUnavailable, Lang::Ja) => "画像は表示しません",
            (Self::BackOne, Lang::En) => "Back one",
            (Self::BackOne, Lang::Ja) => "1 手戻る",
            (Self::Beginning, Lang::En) => "Start",
            (Self::Beginning, Lang::Ja) => "先頭へ",
            (Self::Analyzing, Lang::En) => "Analyzing…",
            (Self::Analyzing, Lang::Ja) => "解析中…",
            (Self::Estimate, Lang::En) => "estimate:",
            (Self::Estimate, Lang::Ja) => "推定:",
            (Self::Ahead, Lang::En) => "ahead",
            (Self::Ahead, Lang::Ja) => "優勢",
            (Self::Even, Lang::En) => "even",
            (Self::Even, Lang::Ja) => "互角",
            (Self::Behind, Lang::En) => "behind",
            (Self::Behind, Lang::Ja) => "劣勢",
            (Self::Blunder, Lang::En) => "blunder",
            (Self::Blunder, Lang::Ja) => "悪手",
            (Self::Blunders, Lang::En) => "Blunders",
            (Self::Blunders, Lang::Ja) => "悪手の数",
            (Self::HintsUsed, Lang::En) => "Hints",
            (Self::HintsUsed, Lang::Ja) => "ヒント",
        }
    }
}

/// 画像方式の判定理由（[`GraphicsReason`]）を英日の文言にする．共通 crate は文言を持たない．
pub trait GraphicsReasonText {
    fn text(self, lang: Lang) -> String;
}

impl GraphicsReasonText for GraphicsReason {
    fn text(self, lang: Lang) -> String {
        match self {
            Self::Disabled => Msg::GraphicsDisabled.text(lang).to_owned(),
            Self::NotTerminal => Msg::GraphicsNotTerminal.text(lang).to_owned(),
            Self::MultiplexerAuto => Msg::GraphicsMultiplexerAuto.text(lang).to_owned(),
            Self::Detected(mode) => format!("{} {mode}", Msg::GraphicsDetected.text(lang)),
            Self::Explicit(mode) => format!("{mode} {}", Msg::GraphicsExplicit.text(lang)),
            Self::ExplicitWithWindowSize => Msg::GraphicsExplicitWindowSize.text(lang).to_owned(),
            Self::NoImageProtocol => Msg::GraphicsNoImageProtocol.text(lang).to_owned(),
            Self::QueryUnavailable => Msg::GraphicsQueryUnavailable.text(lang).to_owned(),
            Self::MissingCellSize(mode) => format!("{mode}: {}", Msg::GraphicsMissingCellSize.text(lang)),
        }
    }
}
