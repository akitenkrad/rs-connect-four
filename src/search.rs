//! Negamax，αβ枝刈り，置換表，反復深化による局面探索．

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::game::{BoardSize, Disc, Evaluation, Game, has_four};

const MATE: i32 = 1_000_000;
const MAX_PLIES: i32 = 100;
const INF: i32 = 2_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchLimits {
    pub max_depth: Option<u8>,
    pub time_limit: Option<Duration>,
}

impl SearchLimits {
    pub const fn unlimited() -> Self {
        Self {
            max_depth: None,
            time_limit: None,
        }
    }

    pub const fn depth(depth: u8) -> Self {
        Self {
            max_depth: Some(depth),
            time_limit: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub evaluations: Vec<Option<Evaluation>>,
    pub completed_depth: u8,
    pub exhaustive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    red: u128,
    yellow: u128,
    red_to_move: bool,
}

#[derive(Clone, Copy)]
struct Position {
    size: BoardSize,
    red: u128,
    yellow: u128,
    heights: [u8; 10],
    red_to_move: bool,
    moves: u8,
}

impl Position {
    fn from_game(game: &Game) -> Self {
        let (red, yellow) = game.bitboards();
        let mut heights = [0; 10];
        let occupied = red | yellow;
        for (column, height) in heights.iter_mut().enumerate().take(game.size.cols) {
            let offset = column * game.size.stride();
            let mask = ((1_u128 << game.size.rows) - 1) << offset;
            *height = ((occupied & mask) >> offset).count_ones() as u8;
        }
        Self {
            size: game.size,
            red,
            yellow,
            heights,
            red_to_move: game.disc_for(game.to_move) == Disc::Red,
            moves: game.history.len() as u8,
        }
    }

    fn key(self) -> Key {
        Key {
            red: self.red,
            yellow: self.yellow,
            red_to_move: self.red_to_move,
        }
    }

    fn legal(self, column: usize) -> bool {
        column < self.size.cols && usize::from(self.heights[column]) < self.size.rows
    }

    fn play(self, column: usize) -> Self {
        let mut next = self;
        let row = usize::from(next.heights[column]);
        let bit = 1_u128 << (column * next.size.stride() + row);
        if next.red_to_move {
            next.red |= bit;
        } else {
            next.yellow |= bit;
        }
        next.heights[column] += 1;
        next.red_to_move = !next.red_to_move;
        next.moves += 1;
        next
    }

    fn previous_player_won(self) -> bool {
        let bits = if self.red_to_move { self.yellow } else { self.red };
        has_four(bits, self.size.stride())
    }

    fn full(self) -> bool {
        usize::from(self.moves) == self.size.cells()
    }

    fn ordered_columns(self) -> Vec<usize> {
        let center = (self.size.cols - 1) as isize;
        let mut columns = (0..self.size.cols).filter(|&column| self.legal(column)).collect::<Vec<_>>();
        columns.sort_by_key(|&column| ((2 * column as isize - center).abs(), column));
        columns
    }
}

#[derive(Clone, Copy)]
enum Bound {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone, Copy)]
struct Entry {
    depth: u8,
    value: i32,
    bound: Bound,
}

struct Context {
    table: HashMap<Key, Entry>,
    deadline: Option<Instant>,
    nodes: u64,
    aborted: bool,
}

impl Context {
    fn expired(&mut self) -> bool {
        self.nodes = self.nodes.wrapping_add(1);
        if self.nodes & 0xff != 0 {
            return false;
        }
        let expired = self.deadline.is_some_and(|deadline| Instant::now() >= deadline);
        self.aborted |= expired;
        expired
    }
}

pub fn search(game: &Game, limits: SearchLimits) -> SearchResult {
    let mut result = SearchResult {
        evaluations: vec![None; game.size.cols],
        completed_depth: 0,
        exhaustive: false,
    };
    if game.is_over() {
        return result;
    }

    let root = Position::from_game(game);
    let remaining = game.size.cells().saturating_sub(game.history.len()) as u8;
    let target_depth = limits.max_depth.unwrap_or(remaining).min(remaining).max(1);
    let deadline = limits.time_limit.map(|duration| Instant::now() + duration);
    let mut context = Context {
        table: HashMap::new(),
        deadline,
        nodes: 0,
        aborted: false,
    };

    for depth in 1..=target_depth {
        if deadline.is_some_and(|end| Instant::now() >= end) {
            break;
        }
        context.aborted = false;
        let mut iteration = vec![None; game.size.cols];
        for column in root.ordered_columns() {
            let child = root.play(column);
            let value = if child.previous_player_won() {
                MATE - 1
            } else if child.full() {
                0
            } else {
                -negamax(&child, depth.saturating_sub(1), 1, -INF, INF, &mut context)
            };
            if context.aborted {
                break;
            }
            iteration[column] = Some(to_evaluation(value));
        }
        if context.aborted {
            break;
        }
        result.evaluations = iteration;
        result.completed_depth = depth;
        result.exhaustive = depth >= remaining;
        if result.exhaustive {
            break;
        }
    }

    if result.completed_depth == 0 {
        for column in root.ordered_columns() {
            result.evaluations[column] = Some(Evaluation::Unknown);
        }
    }
    result
}

fn negamax(position: &Position, depth: u8, ply: u16, mut alpha: i32, mut beta: i32, context: &mut Context) -> i32 {
    if context.expired() {
        return 0;
    }
    if depth == 0 {
        return heuristic(*position);
    }

    let key = position.key();
    let original_alpha = alpha;
    let original_beta = beta;
    if let Some(entry) = context.table.get(&key).copied().filter(|entry| entry.depth >= depth) {
        match entry.bound {
            Bound::Exact => return entry.value,
            Bound::Lower => alpha = alpha.max(entry.value),
            Bound::Upper => beta = beta.min(entry.value),
        }
        if alpha >= beta {
            return entry.value;
        }
    }

    let mut best = -INF;
    for column in position.ordered_columns() {
        let child = position.play(column);
        let value = if child.previous_player_won() {
            MATE - i32::from(ply + 1)
        } else if child.full() {
            0
        } else {
            -negamax(&child, depth - 1, ply + 1, -beta, -alpha, context)
        };
        if context.aborted {
            return 0;
        }
        best = best.max(value);
        alpha = alpha.max(value);
        if alpha >= beta {
            break;
        }
    }

    if best == -INF {
        best = 0;
    }
    let bound = if best <= original_alpha {
        Bound::Upper
    } else if best >= original_beta {
        Bound::Lower
    } else {
        Bound::Exact
    };
    context.table.insert(key, Entry { depth, value: best, bound });
    best
}

fn heuristic(position: Position) -> i32 {
    let (mine, theirs) = if position.red_to_move {
        (position.red, position.yellow)
    } else {
        (position.yellow, position.red)
    };
    let mut score = 0_i32;
    let directions = [(1_isize, 0_isize), (0, 1), (1, 1), (1, -1)];
    for row in 0..position.size.rows {
        for col in 0..position.size.cols {
            for (dc, dr) in directions {
                let end_col = col as isize + dc * 3;
                let end_row = row as isize + dr * 3;
                if end_col < 0 || end_row < 0 || end_col >= position.size.cols as isize || end_row >= position.size.rows as isize {
                    continue;
                }
                let mut own_count = 0;
                let mut their_count = 0;
                for step in 0..4 {
                    let x = (col as isize + dc * step) as usize;
                    let y = (row as isize + dr * step) as usize;
                    let bit = 1_u128 << (x * position.size.stride() + y);
                    own_count += i32::from(mine & bit != 0);
                    their_count += i32::from(theirs & bit != 0);
                }
                if own_count == 0 || their_count == 0 {
                    score += line_value(own_count) - line_value(their_count);
                }
            }
        }
    }
    for column in 0..position.size.cols {
        let distance = (2 * column as isize - (position.size.cols - 1) as isize).unsigned_abs() as i32;
        let weight = (position.size.cols as i32 - distance).max(1);
        for row in 0..usize::from(position.heights[column]) {
            let bit = 1_u128 << (column * position.size.stride() + row);
            if mine & bit != 0 {
                score += weight;
            } else if theirs & bit != 0 {
                score -= weight;
            }
        }
    }
    score.clamp(-50_000, 50_000)
}

const fn line_value(count: i32) -> i32 {
    match count {
        1 => 2,
        2 => 14,
        3 => 120,
        _ => 0,
    }
}

fn to_evaluation(value: i32) -> Evaluation {
    if value >= MATE - MAX_PLIES {
        Evaluation::Win((MATE - value) as u16)
    } else if value <= -MATE + MAX_PLIES {
        Evaluation::Loss((MATE + value) as u16)
    } else {
        Evaluation::Score(value)
    }
}

/// 探索結果から，早い勝ち，未証明の高評価，遅い負けの順で最善列を返す．
pub fn best_moves(result: &SearchResult) -> Vec<usize> {
    let Some(best) = result
        .evaluations
        .iter()
        .flatten()
        .copied()
        .reduce(|current, candidate| if better(candidate, current) { candidate } else { current })
    else {
        return Vec::new();
    };
    result
        .evaluations
        .iter()
        .enumerate()
        .filter_map(|(column, value)| (*value == Some(best)).then_some(column))
        .collect()
}

fn better(candidate: Evaluation, current: Evaluation) -> bool {
    match (candidate, current) {
        (Evaluation::Win(a), Evaluation::Win(b)) => a < b,
        (Evaluation::Win(_), _) => true,
        (_, Evaluation::Win(_)) => false,
        (Evaluation::Score(a), Evaluation::Score(b)) => a > b,
        (Evaluation::Score(_), _) => true,
        (_, Evaluation::Score(_)) => false,
        (Evaluation::Unknown, Evaluation::Loss(_)) => true,
        (Evaluation::Loss(_), Evaluation::Unknown) => false,
        (Evaluation::Unknown, Evaluation::Unknown) => false,
        (Evaluation::Loss(a), Evaluation::Loss(b)) => a > b,
    }
}
