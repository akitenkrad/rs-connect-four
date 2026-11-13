//! CPU プレイヤーと，依存を増やさない xorshift 乱数．

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::game::{Evaluation, Game};
use crate::i18n::{Lang, Msg};
use crate::search::{SearchLimits, best_moves, search};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Strong,
}

impl Difficulty {
    pub const fn next(self) -> Self {
        match self {
            Self::Easy => Self::Normal,
            Self::Normal => Self::Strong,
            Self::Strong => Self::Easy,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Easy => Msg::Easy.text(lang),
            Self::Normal => Msg::Normal.text(lang),
            Self::Strong => Msg::Strong.text(lang),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn seeded() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        Self::from_seed(seed)
    }

    pub const fn from_seed(seed: u64) -> Self {
        Self(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }

    pub fn range(&mut self, low: usize, high: usize) -> usize {
        debug_assert!(low <= high);
        low + self.next_u64() as usize % (high - low + 1)
    }

    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1_u64 << 24) as f32
    }

    pub fn chance(&mut self, percent: u32) -> bool {
        self.range(0, 99) < percent as usize
    }
}

/// 難易度に応じて合法列を一つ選ぶ．終局局面では `None`．
pub fn choose(game: &Game, difficulty: Difficulty, rng: &mut Rng) -> Option<usize> {
    let legal = game.legal_moves();
    if legal.is_empty() {
        return None;
    }

    let wins = immediate_wins(game);
    if !wins.is_empty() {
        return Some(random_item(&wins, rng));
    }

    let opponent_wins = immediate_wins_for_opponent(game);
    let blocks = if opponent_wins.is_empty() {
        Vec::new()
    } else {
        legal
            .iter()
            .copied()
            .filter(|&column| {
                let mut next = game.clone();
                next.play(column).expect("candidate is legal");
                immediate_wins(&next).is_empty()
            })
            .collect::<Vec<_>>()
    };
    let must_block = !blocks.is_empty() && (difficulty != Difficulty::Easy || rng.chance(55));
    if must_block && blocks.len() == 1 {
        return blocks.first().copied();
    }

    let limits = match difficulty {
        Difficulty::Easy => SearchLimits::depth(2),
        Difficulty::Normal => SearchLimits {
            max_depth: Some(6),
            time_limit: Some(Duration::from_millis(300)),
        },
        Difficulty::Strong => SearchLimits {
            max_depth: None,
            time_limit: Some(Duration::from_millis(1_000)),
        },
    };
    let result = search(game, limits);
    let allowed = if must_block { &blocks } else { &legal };
    let mut candidates = best_moves(&result)
        .into_iter()
        .filter(|column| allowed.contains(column))
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        candidates.extend(allowed.iter().copied());
    }

    if difficulty == Difficulty::Easy && !rng.chance(60) {
        let upper = allowed.len().saturating_sub(1);
        return allowed.get(rng.range(0, upper)).copied();
    }
    Some(random_item(&candidates, rng))
}

fn immediate_wins(game: &Game) -> Vec<usize> {
    game.legal_moves()
        .into_iter()
        .filter(|&column| {
            let mover = game.to_move;
            let mut next = game.clone();
            next.play(column).expect("candidate is legal");
            matches!(next.outcome(), Some(crate::game::Outcome::Win { side, .. }) if side == mover)
        })
        .collect()
}

fn immediate_wins_for_opponent(game: &Game) -> Vec<usize> {
    let mut opponent = game.clone();
    opponent.to_move = game.to_move.other();
    immediate_wins(&opponent)
}

fn random_item(items: &[usize], rng: &mut Rng) -> usize {
    items[rng.range(0, items.len() - 1)]
}

/// UI が評価内容を短く説明するときに使う．
pub fn evaluation_label(value: Evaluation, lang: Lang) -> &'static str {
    match value {
        Evaluation::Win(_) => Msg::HighlightWinning.text(lang),
        Evaluation::Loss(_) => Msg::CannotAvoidLoss.text(lang),
        Evaluation::Score(_) => Msg::PromisingColumn.text(lang),
        Evaluation::Unknown => Msg::SearchTimedOut.text(lang),
    }
}
