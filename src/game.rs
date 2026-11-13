//! 四目並べのルールと，列番兵付き `u128` ビットボード．

use std::error::Error;
use std::fmt;

use crate::i18n::{Lang, Msg};

pub const DEFAULT_COLS: usize = 7;
pub const DEFAULT_ROWS: usize = 6;
pub const MIN_COLS: usize = 4;
pub const MAX_COLS: usize = 10;
pub const MIN_ROWS: usize = 4;
pub const MAX_ROWS: usize = 9;

/// 盤の列数と行数．行 0 は盤の最下段を表す．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BoardSize {
    pub cols: usize,
    pub rows: usize,
}

impl BoardSize {
    pub fn new(cols: usize, rows: usize) -> Result<Self, BoardSizeError> {
        if !(MIN_COLS..=MAX_COLS).contains(&cols) || !(MIN_ROWS..=MAX_ROWS).contains(&rows) {
            return Err(BoardSizeError { cols, rows });
        }
        Ok(Self { cols, rows })
    }

    pub const fn stride(self) -> usize {
        self.rows + 1
    }

    pub const fn cells(self) -> usize {
        self.cols * self.rows
    }
}

impl Default for BoardSize {
    fn default() -> Self {
        Self {
            cols: DEFAULT_COLS,
            rows: DEFAULT_ROWS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoardSizeError {
    pub cols: usize,
    pub rows: usize,
}

impl fmt::Display for BoardSizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "board size must be {MIN_COLS}..={MAX_COLS} columns and {MIN_ROWS}..={MAX_ROWS} rows (got {}x{})",
            self.cols, self.rows
        )
    }
}

impl Error for BoardSizeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Disc {
    Red,
    Yellow,
}

impl Disc {
    pub const fn other(self) -> Self {
        match self {
            Self::Red => Self::Yellow,
            Self::Yellow => Self::Red,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Red => Msg::Red.text(lang),
            Self::Yellow => Msg::Yellow.text(lang),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Human,
    Cpu,
}

impl Side {
    pub const fn other(self) -> Self {
        match self {
            Self::Human => Self::Cpu,
            Self::Cpu => Self::Human,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Human => lang.default_human_name(),
            Self::Cpu => lang.default_cpu_name(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub col: usize,
    pub row: usize,
}

impl Cell {
    pub const fn new(col: usize, row: usize) -> Self {
        Self { col, row }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win { side: Side, cells: Vec<Cell> },
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    OutOfRange,
    ColumnFull,
    GameOver,
}

impl fmt::Display for MoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutOfRange => "column is out of range",
            Self::ColumnFull => "column is full",
            Self::GameOver => "game is already over",
        })
    }
}

impl Error for MoveError {}

/// ある列を選んだ手番側から見た探索評価．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Evaluation {
    /// 読み切って証明した勝ち．数値は選択した手を含む終局までの手数．
    Win(u16),
    /// 読み切って証明した負け．数値は選択した手を含む終局までの手数．
    Loss(u16),
    /// 深さ打ち切り時のヒューリスティック値．完全読みの引き分けは 0．
    Score(i32),
    /// 時間切れでその列の反復を一度も完了できなかった場合．
    Unknown,
}

/// 進行中または終局済みの対局．先手は必ず赤を使う．
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub size: BoardSize,
    pub first: Side,
    pub to_move: Side,
    pub history: Vec<(Side, usize)>,
    red: u128,
    yellow: u128,
}

impl Game {
    pub fn new(size: BoardSize, first: Side) -> Self {
        Self {
            size,
            first,
            to_move: first,
            history: Vec::with_capacity(size.cells()),
            red: 0,
            yellow: 0,
        }
    }

    pub fn disc_for(&self, side: Side) -> Disc {
        if side == self.first { Disc::Red } else { Disc::Yellow }
    }

    pub fn side_for(&self, disc: Disc) -> Side {
        if disc == Disc::Red { self.first } else { self.first.other() }
    }

    pub fn disc_at(&self, cell: Cell) -> Option<Disc> {
        if cell.col >= self.size.cols || cell.row >= self.size.rows {
            return None;
        }
        let bit = self.bit(cell.col, cell.row);
        if self.red & bit != 0 {
            Some(Disc::Red)
        } else if self.yellow & bit != 0 {
            Some(Disc::Yellow)
        } else {
            None
        }
    }

    pub fn legal_moves(&self) -> Vec<usize> {
        if self.outcome().is_some() {
            return Vec::new();
        }
        (0..self.size.cols)
            .filter(|&column| self.column_height(column) < self.size.rows)
            .collect()
    }

    pub fn play(&mut self, column: usize) -> Result<(), MoveError> {
        if column >= self.size.cols {
            return Err(MoveError::OutOfRange);
        }
        if self.outcome().is_some() {
            return Err(MoveError::GameOver);
        }
        let row = self.column_height(column);
        if row >= self.size.rows {
            return Err(MoveError::ColumnFull);
        }

        let side = self.to_move;
        let bit = self.bit(column, row);
        match self.disc_for(side) {
            Disc::Red => self.red |= bit,
            Disc::Yellow => self.yellow |= bit,
        }
        self.history.push((side, column));
        self.to_move = side.other();
        Ok(())
    }

    pub fn outcome(&self) -> Option<Outcome> {
        for (disc, bits) in [(Disc::Red, self.red), (Disc::Yellow, self.yellow)] {
            if has_four(bits, self.size.stride())
                && let Some(cells) = self.winning_cells(disc)
            {
                return Some(Outcome::Win {
                    side: self.side_for(disc),
                    cells,
                });
            }
        }
        (self.history.len() == self.size.cells()).then_some(Outcome::Draw)
    }

    pub fn is_over(&self) -> bool {
        self.outcome().is_some()
    }

    pub fn landing_row(&self, column: usize) -> Option<usize> {
        if column >= self.size.cols {
            return None;
        }
        let row = self.column_height(column);
        (row < self.size.rows).then_some(row)
    }

    pub fn last_cell(&self) -> Option<Cell> {
        self.history
            .last()
            .and_then(|&(_, column)| self.column_height(column).checked_sub(1).map(|row| Cell::new(column, row)))
    }

    pub(crate) const fn bitboards(&self) -> (u128, u128) {
        (self.red, self.yellow)
    }

    fn bit(&self, column: usize, row: usize) -> u128 {
        1_u128 << (column * self.size.stride() + row)
    }

    fn column_height(&self, column: usize) -> usize {
        let occupied = self.red | self.yellow;
        let offset = column * self.size.stride();
        let mask = ((1_u128 << self.size.rows) - 1) << offset;
        ((occupied & mask) >> offset).count_ones() as usize
    }

    fn winning_cells(&self, disc: Disc) -> Option<Vec<Cell>> {
        let directions = [(1_isize, 0_isize), (0, 1), (1, 1), (1, -1)];
        for row in 0..self.size.rows {
            for col in 0..self.size.cols {
                if self.disc_at(Cell::new(col, row)) != Some(disc) {
                    continue;
                }
                for (dc, dr) in directions {
                    let previous_col = col as isize - dc;
                    let previous_row = row as isize - dr;
                    if self.cell_has_disc(previous_col, previous_row, disc) {
                        continue;
                    }
                    let mut cells = Vec::new();
                    let mut x = col as isize;
                    let mut y = row as isize;
                    while self.cell_has_disc(x, y, disc) {
                        cells.push(Cell::new(x as usize, y as usize));
                        x += dc;
                        y += dr;
                    }
                    if cells.len() >= 4 {
                        return Some(cells);
                    }
                }
            }
        }
        None
    }

    fn cell_has_disc(&self, col: isize, row: isize, disc: Disc) -> bool {
        col >= 0
            && row >= 0
            && (col as usize) < self.size.cols
            && (row as usize) < self.size.rows
            && self.disc_at(Cell::new(col as usize, row as usize)) == Some(disc)
    }
}

/// 列表記 `a`〜`j` または 1 始まりの数字を内部列へ変換する．
pub fn parse_column(text: &str, cols: usize) -> Option<usize> {
    let column = if text.len() == 1 {
        let byte = text.as_bytes()[0].to_ascii_lowercase();
        if byte.is_ascii_lowercase() {
            usize::from(byte - b'a')
        } else {
            text.parse::<usize>().ok()?.checked_sub(1)?
        }
    } else {
        text.parse::<usize>().ok()?.checked_sub(1)?
    };
    (column < cols).then_some(column)
}

pub fn column_name(column: usize) -> String {
    if column >= MAX_COLS {
        "?".into()
    } else {
        char::from(b'a' + column as u8).to_string()
    }
}

pub(crate) fn has_four(bits: u128, stride: usize) -> bool {
    [1, stride, stride - 1, stride + 1].into_iter().any(|shift| {
        let pairs = bits & (bits >> shift);
        pairs & (pairs >> (2 * shift)) != 0
    })
}
