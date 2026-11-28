//! 結果画面の «評価の推移の帯» の推定と悪手の判定．UI に依存しない．
//!
//! 四目並べは盤が大きいと読み切れないので，帯の値は **推定** である．各手を指した後の局面を，
//! CPU と同じ探索 [`search::search`] で深さ [`ESTIMATE_DEPTH`] に固定し，時間制限なしで評価する
//! （同じ局面にはいつも同じ値が出る）．局面の値は «手番側の最善の列の評価»（[`search::best_moves`] が選ぶ列の値）で，
//! それを表示する側（`perspective`）の視点に直して並べる．
//!
//! - 探索が勝ち・負けを読み切ったとき（[`Evaluation::Win`]・[`Evaluation::Loss`]）はその値を使う．
//! - 終局した局面は探索せず，実際の勝敗（[`Game::outcome`]）から値を決める（勝った側の `Win(0)`，引き分けは `Score(0)`）．
//! - 3 段階（優勢・互角・劣勢）は [`AHEAD_SCORE`] で分ける．
//! - 悪手は «指した側から見た評価が [`BLUNDER_DROP`] 以上下がった手»．読み切った勝ちから互角以下・負けへの転落も悪手．
//!   指す前に既に読み切りの負けだった手は悪手にしない．
//!
//! 閾値と深さを選んだ根拠（`examples/records/` の全棋譜の評価の列）は `docs/development.md` と
//! テスト（`tests/all/analysis.rs`）にある．

use crate::game::{BoardSize, Evaluation, Game, Outcome, Side};
use crate::search::{SearchLimits, best_moves, search};

/// 推定に使う探索の深さ（手）．最大の盤（10×9）でも 1 手あたり release で 50 ms 程度に収まる値．
pub const ESTIMATE_DEPTH: u8 = 4;
/// 優勢・劣勢とみなすヒューリスティック値の絶対値の下限．これより小さい値は互角．
pub const AHEAD_SCORE: i32 = 100;
/// 悪手とみなす，指した側から見たヒューリスティック値の下がり幅の下限．
pub const BLUNDER_DROP: i32 = 100;

/// 表示する側から見た局面の段階．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Standing {
    Ahead,
    Even,
    Behind,
}

/// 帯の 1 区画（1 手）．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailPoint {
    /// この手を指した側．
    pub mover: Side,
    /// 指した列．
    pub column: usize,
    /// この手を指した後の局面の，`perspective` の側から見た値．
    pub value: Evaluation,
    /// `value` の段階．
    pub standing: Standing,
    /// 悪手か（[`is_blunder`]）．
    pub blunder: bool,
}

/// 値を相手の側から見た値に直す（negamax の符号の反転）．
pub fn flip(value: Evaluation) -> Evaluation {
    match value {
        Evaluation::Win(plies) => Evaluation::Loss(plies),
        Evaluation::Loss(plies) => Evaluation::Win(plies),
        Evaluation::Score(score) => Evaluation::Score(-score),
        Evaluation::Unknown => Evaluation::Unknown,
    }
}

/// 手番側から見た値 `value` を，`perspective` の側から見た値に直す．
pub fn from_perspective(value: Evaluation, to_move: Side, perspective: Side) -> Evaluation {
    if to_move == perspective { value } else { flip(value) }
}

/// 局面の値（手番側から見た値）．終局していれば実際の勝敗，そうでなければ深さ `depth` の探索の最善値．
pub fn position_value(game: &Game, depth: u8) -> Evaluation {
    match game.outcome() {
        Some(Outcome::Win { side, .. }) => {
            if side == game.to_move {
                Evaluation::Win(0)
            } else {
                Evaluation::Loss(0)
            }
        }
        Some(Outcome::Draw) => Evaluation::Score(0),
        None => {
            let result = search(game, SearchLimits::depth(depth));
            best_moves(&result)
                .first()
                .and_then(|&column| result.evaluations[column])
                .unwrap_or(Evaluation::Unknown)
        }
    }
}

/// 値の段階．
pub fn standing(value: Evaluation) -> Standing {
    match value {
        Evaluation::Win(_) => Standing::Ahead,
        Evaluation::Loss(_) => Standing::Behind,
        Evaluation::Score(score) if score >= AHEAD_SCORE => Standing::Ahead,
        Evaluation::Score(score) if score <= -AHEAD_SCORE => Standing::Behind,
        Evaluation::Score(_) | Evaluation::Unknown => Standing::Even,
    }
}

/// 悪手か．`before` は指す前の局面の，`after` は指した後の局面の値で，どちらも **指した側** から見た値．
///
/// - 指す前が読み切りの負けなら悪手にしない（もう取り返せない）．
/// - 指す前が読み切りの勝ちなら，指した後に優勢を保てない（互角以下・負け）とき悪手．
/// - 指した後が読み切りの負けなら悪手（指す前は負けと決まっていなかった）．
/// - どちらもヒューリスティック値なら，[`BLUNDER_DROP`] 以上下がったとき悪手．
pub fn is_blunder(before: Evaluation, after: Evaluation) -> bool {
    match (before, after) {
        (Evaluation::Loss(_), _) | (Evaluation::Unknown, _) | (_, Evaluation::Unknown) => false,
        (Evaluation::Win(_), after) => standing(after) != Standing::Ahead,
        (_, Evaluation::Loss(_)) => true,
        (Evaluation::Score(_), Evaluation::Win(_)) => false,
        (Evaluation::Score(before), Evaluation::Score(after)) => before - after >= BLUNDER_DROP,
    }
}

/// 盤の大きさ `size`・先手 `first` から始めて，`moves`（列）の各手を指した後の局面を，
/// `perspective` の側から見た値で並べる．合法でない手に出会ったら，そこまでの点を返す．
pub fn evaluation_trail(size: BoardSize, first: Side, moves: &[usize], perspective: Side, depth: u8) -> Vec<TrailPoint> {
    let mut game = Game::new(size, first);
    let mut points = Vec::with_capacity(moves.len());
    // 指す前の局面の値（手番側＝指す側から見た値）．
    let mut before = position_value(&game, depth);
    for &column in moves {
        let mover = game.to_move;
        if game.play(column).is_err() {
            break;
        }
        let after_to_move = position_value(&game, depth);
        // 指した後は相手の手番なので，指した側から見た値は符号を反転したもの．
        let after_mover = flip(after_to_move);
        let value = from_perspective(after_to_move, game.to_move, perspective);
        points.push(TrailPoint {
            mover,
            column,
            value,
            standing: standing(value),
            blunder: is_blunder(before, after_mover),
        });
        before = after_to_move;
    }
    points
}

/// 側ごとの悪手の数．
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlunderCounts {
    pub human: usize,
    pub cpu: usize,
}

impl BlunderCounts {
    pub fn of(&self, side: Side) -> usize {
        match side {
            Side::Human => self.human,
            Side::Cpu => self.cpu,
        }
    }
}

/// 悪手の数（側ごと）．
pub fn blunder_counts(points: &[TrailPoint]) -> BlunderCounts {
    points
        .iter()
        .filter(|point| point.blunder)
        .fold(BlunderCounts::default(), |mut counts, point| {
            match point.mover {
                Side::Human => counts.human += 1,
                Side::Cpu => counts.cpu += 1,
            }
            counts
        })
}
