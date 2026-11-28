//! 盤を 1 枚の画像に描き，端末の画像プロトコルで置く．
//!
//! 画像の領域は文字の描画（`draw_board`）の «予告の行＋格子» の部分にぴったり合わせる．
//! 列ごとの評価の行（上）と列の名前の行（下）は文字のまま．
//! 盤の板（`CELL_BG`・`CELL_EDGE` の色調）に丸い穴を開け，円盤は `disc_color` の丸に
//! 上が明るく下が暗い光沢を付けて描く．選択中の列は `ACCENT`，ヒントの列は `YELLOW` の縁で示す．
//! 勝ちの 4 つは，文字の描画のような明滅はさせず，4 つの中心を貫く `DANGER` の線（端は丸め）と
//! 穴の縁の強調で示す（画像を送り直さないため）．落ちる円盤の位置は 1/4 行ごとに量子化する．
//! [`BoardImageCache`] は «盤の状態・大きさ・選択列・ヒント列・勝ちのセル・予告・落下の位置（量子化）・
//! 1 セルの画素数» を鍵に，同じ鍵の画像と protocol を作り直さずに使い回す．

use ratatui::layout::{Rect, Size};
use ratatui_image::protocol::Protocol;
use term_graphics::image_cache::ImageCache;
use tiny_skia::{Color, FillRule, LineCap, Paint, Path, PathBuilder, Pixmap, PremultipliedColorU8, Stroke, Transform};

use super::{ACCENT, BG, CELL_BG, CELL_EDGE, CELL_HEIGHT, CELL_WIDTH, DANGER, Rgb, YELLOW, disc_color, shade};
use crate::app::{App, Hint, Screen};
use crate::game::{BoardSize, Cell, Disc, Outcome};
use crate::graphics::{CellPixels, GraphicsDetection};

/// 落ちる円盤の位置を 1 行あたり何段に量子化するか．
pub const FALL_STEPS_PER_ROW: i32 = 4;
/// キャッシュに持つ画像の数の上限（最大の盤で落下 1 回分が収まる数）．
const CACHE_LIMIT: usize = 48;
/// 穴の半径（穴を置く枠の短い辺の半分に対する比）．
const HOLE_FILL: f32 = 0.8;
/// 円盤の半径（穴の半径に対する比）．
const DISC_FILL: f32 = 0.84;
/// 予告の円盤の本体の色の濃さ（背景から円盤の色へ寄せる割合）．
const PREVIEW_MIX: f32 = 0.55;
/// 穴の中（盤の向こう側）の色．
pub const HOLE: Rgb = (12, 12, 20);

/// 盤の画像の大きさ（セル）．幅は «列数 × 1 列のセル幅»，高さは «予告の 1 行＋行数 × 1 行のセル高»．
pub const fn board_cells(size: BoardSize) -> (u16, u16) {
    (size.cols as u16 * CELL_WIDTH, size.rows as u16 * CELL_HEIGHT + 1)
}

/// 予告の円盤の本体の色．
pub fn preview_color(disc: Disc) -> Rgb {
    lerp(BG, disc_color(disc), PREVIEW_MIX)
}

/// 落ちている円盤．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FallingScene {
    /// 落ちる先のセル．
    pub cell: Cell,
    pub disc: Disc,
    /// いま見えている行（下から数える．`rows` が盤の上）を [`FALL_STEPS_PER_ROW`] 倍して丸めたもの．
    pub position: i32,
}

impl FallingScene {
    /// 見えている行（小数）．
    pub fn visible_row(&self) -> f32 {
        self.position as f32 / FALL_STEPS_PER_ROW as f32
    }
}

/// 見えている行 `visible`（小数）を量子化する．
pub fn fall_position(visible: f32) -> i32 {
    (visible * FALL_STEPS_PER_ROW as f32).round() as i32
}

/// 画像 1 枚の中身．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BoardScene {
    pub size: BoardSize,
    /// 置かれている円盤（`row * cols + col`．行は下から数える）．落ちている途中のセルは空にする．
    pub cells: Vec<Option<Disc>>,
    /// 選択中の列（見せないときは `None`）．
    pub selected: Option<usize>,
    /// ヒントの列．
    pub hinted: Vec<usize>,
    /// 勝ちのセル（並べ替え済み）．
    pub winning: Vec<Cell>,
    /// 予告の円盤（列と色）．
    pub preview: Option<(usize, Disc)>,
    pub falling: Option<FallingScene>,
}

impl BoardScene {
    /// 空の盤．
    pub fn empty(size: BoardSize) -> Self {
        Self {
            size,
            cells: vec![None; size.cols * size.rows],
            selected: None,
            hinted: Vec::new(),
            winning: Vec::new(),
            preview: None,
            falling: None,
        }
    }

    /// アプリの状態から画像の中身を作る．文字の描画（`draw_board`）と同じ条件で選択・ヒント・予告を見せる．
    pub fn from_app(app: &App) -> Self {
        let size = app.game.size;
        let showing = app.human_can_act() || app.cpu.as_ref().is_some_and(|turn| turn.showing);
        let falling = app.placement.as_ref().map(|placement| FallingScene {
            cell: placement.cell,
            disc: placement.disc,
            position: fall_position(placement.visible_row(size.rows)),
        });
        let mut cells = vec![None; size.cols * size.rows];
        for row in 0..size.rows {
            for col in 0..size.cols {
                let cell = Cell::new(col, row);
                if falling.is_some_and(|falling| falling.cell == cell) {
                    continue;
                }
                cells[row * size.cols + col] = app.game.disc_at(cell);
            }
        }
        let mut winning = match app.game.outcome() {
            Some(Outcome::Win { cells, .. }) => cells,
            Some(Outcome::Draw) | None => Vec::new(),
        };
        winning.sort();
        let preview = (falling.is_none() && app.screen == Screen::Playing && showing && app.game.landing_row(app.cursor).is_some())
            .then(|| (app.cursor, app.game.disc_for(app.game.to_move)));
        Self {
            size,
            cells,
            selected: showing.then_some(app.cursor),
            hinted: match &app.hint {
                Hint::Moves { columns, .. } => columns.clone(),
                Hint::None | Hint::Thinking => Vec::new(),
            },
            winning,
            preview,
            falling,
        }
    }

    /// 画像の大きさ（セル）．
    pub fn cells_size(&self) -> (u16, u16) {
        board_cells(self.size)
    }

    /// `cell` の円盤．
    pub fn disc_at(&self, cell: Cell) -> Option<Disc> {
        self.cells.get(cell.row * self.size.cols + cell.col).copied().flatten()
    }

    /// 置く．
    pub fn set(&mut self, cell: Cell, disc: Option<Disc>) {
        let index = cell.row * self.size.cols + cell.col;
        self.cells[index] = disc;
    }
}

/// `cell` の穴を置く枠（画像の左上からのセル単位）．文字の描画の 1 セル分の背景と同じ位置．
pub fn slot_cells(size: BoardSize, cell: Cell) -> Rect {
    Rect::new(
        cell.col as u16 * CELL_WIDTH,
        1 + (size.rows - cell.row - 1) as u16 * CELL_HEIGHT,
        CELL_WIDTH - 1,
        CELL_HEIGHT,
    )
}

/// 予告の行の `col` 列の領域（セル単位）．
pub fn preview_cells(col: usize) -> Rect {
    Rect::new(col as u16 * CELL_WIDTH, 0, CELL_WIDTH - 1, 1)
}

/// 画像の大きさ（画素）．
pub fn board_pixel_size(cell_pixels: CellPixels, size: BoardSize) -> (u32, u32) {
    let (columns, rows) = board_cells(size);
    (
        u32::from(columns) * u32::from(cell_pixels.width),
        u32::from(rows) * u32::from(cell_pixels.height),
    )
}

/// 盤の寸法（画素）．
#[derive(Clone, Copy, Debug)]
struct Geometry {
    cw: f32,
    ch: f32,
    rows: usize,
    hole: f32,
    rim: f32,
}

impl Geometry {
    fn new(cell: CellPixels, size: BoardSize) -> Self {
        let (cw, ch) = (f32::from(cell.width), f32::from(cell.height));
        let short = (f32::from(CELL_WIDTH - 1) * cw).min(f32::from(CELL_HEIGHT) * ch);
        let hole = short / 2.0 * HOLE_FILL;
        Self {
            cw,
            ch,
            rows: size.rows,
            hole,
            rim: (hole * 0.16).max(2.0),
        }
    }

    /// `col` 列の中心の x．
    fn column_x(&self, col: usize) -> f32 {
        (col as f32 * f32::from(CELL_WIDTH) + f32::from(CELL_WIDTH - 1) / 2.0) * self.cw
    }

    /// 行 `row`（下から数える．小数可）の中心の y．
    fn row_y(&self, row: f32) -> f32 {
        (1.0 + (self.rows as f32 - row - 1.0) * f32::from(CELL_HEIGHT) + f32::from(CELL_HEIGHT) / 2.0) * self.ch
    }

    fn center(&self, cell: Cell) -> (f32, f32) {
        (self.column_x(cell.col), self.row_y(cell.row as f32))
    }

    fn disc_radius(&self) -> f32 {
        self.hole * DISC_FILL
    }
}

/// 穴と円盤の中心（画素）．テストと画像の両方で使う．
pub fn cell_center(cell_pixels: CellPixels, size: BoardSize, cell: Cell) -> (f32, f32) {
    Geometry::new(cell_pixels, size).center(cell)
}

pub(super) fn lerp(from: Rgb, to: Rgb, t: f32) -> Rgb {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8;
    (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
}

fn paint(rgb: Rgb, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(rgb.0, rgb.1, rgb.2, alpha));
    paint.anti_alias = true;
    paint
}

fn fill(pixmap: &mut Pixmap, path: &Path, rgb: Rgb, alpha: u8) {
    pixmap.fill_path(path, &paint(rgb, alpha), FillRule::Winding, Transform::identity(), None);
}

fn stroke(pixmap: &mut Pixmap, path: &Path, rgb: Rgb, alpha: u8, width: f32) {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(path, &paint(rgb, alpha), &stroke, Transform::identity(), None);
}

fn circle(cx: f32, cy: f32, radius: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, radius.max(0.5))
}

fn oval(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    tiny_skia::Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).map(PathBuilder::from_oval)?
}

/// 角を丸めた長方形．
fn round_rect(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let radius = radius.min(width / 2.0).min(height / 2.0).max(0.0);
    let (right, bottom) = (x + width, y + height);
    // 円弧を 3 次ベジェで近似する係数．
    let c = radius * 0.552_284_8;
    let mut builder = PathBuilder::new();
    builder.move_to(x + radius, y);
    builder.line_to(right - radius, y);
    builder.cubic_to(right - radius + c, y, right, y + radius - c, right, y + radius);
    builder.line_to(right, bottom - radius);
    builder.cubic_to(right, bottom - radius + c, right - radius + c, bottom, right - radius, bottom);
    builder.line_to(x + radius, bottom);
    builder.cubic_to(x + radius - c, bottom, x, bottom - radius + c, x, bottom - radius);
    builder.line_to(x, y + radius);
    builder.cubic_to(x, y + radius - c, x + radius - c, y, x + radius, y);
    builder.close();
    builder.finish()
}

/// 円盤を 1 枚描く．下半分を暗く，上を明るくして光沢を出す（文字の描画の上下 2 段の陰影を残す）．
/// 中心付近は `base` の色そのままになる．
pub(super) fn draw_disc(pixmap: &mut Pixmap, cx: f32, cy: f32, radius: f32, base: Rgb) {
    if let Some(path) = circle(cx, cy, radius) {
        fill(pixmap, &path, shade(base, -24), 255);
    }
    if let Some(path) = circle(cx, cy - radius * 0.1, radius * 0.86) {
        fill(pixmap, &path, base, 255);
    }
    if let Some(path) = oval(cx - radius * 0.12, cy - radius * 0.5, radius * 0.5, radius * 0.2) {
        fill(pixmap, &path, shade(base, 28), 210);
    }
}

/// 穴 1 つ分の小さな画像の見た目．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SpriteKey {
    rim: Rgb,
    wide_rim: bool,
    disc: Option<Disc>,
    /// 中心の小数部（1/64 画素単位）．
    fraction: (u8, u8),
}

/// 穴 1 つ分の小さな画像（背景は透明）．
struct Sprite {
    pixmap: Pixmap,
    /// 中心の整数部から小さな画像の左上までの距離（画素）．
    half: i32,
}

impl Sprite {
    fn new(geometry: &Geometry, key: SpriteKey, fx: f32, fy: f32, disc_radius: f32) -> Self {
        let width = if key.wide_rim { geometry.rim * 1.6 } else { geometry.rim };
        let half = (geometry.hole + width / 2.0 + 2.0).ceil() as i32;
        let side = (half * 2 + 1) as u32;
        let mut pixmap = Pixmap::new(side, side).expect("nonzero sprite dimensions");
        let (cx, cy) = (half as f32 + fx, half as f32 + fy);
        if let Some(path) = circle(cx, cy, geometry.hole) {
            fill(&mut pixmap, &path, HOLE, 255);
            stroke(&mut pixmap, &path, key.rim, 255, width);
        }
        if let Some(disc) = key.disc {
            draw_disc(&mut pixmap, cx, cy, disc_radius, disc_color(disc));
        }
        Self { pixmap, half }
    }

    /// 中心の整数部が `(x, y)` になるように重ねる（premultiplied の source-over）．
    fn blend_onto(&self, target: &mut Pixmap, x: i32, y: i32) {
        let (left, top) = (x - self.half, y - self.half);
        let (target_width, target_height) = (target.width() as i32, target.height() as i32);
        let side = self.pixmap.width() as i32;
        let source = self.pixmap.pixels();
        let destination = target.pixels_mut();
        for sy in 0..side {
            let ty = top + sy;
            if !(0..target_height).contains(&ty) {
                continue;
            }
            for sx in 0..side {
                let tx = left + sx;
                if !(0..target_width).contains(&tx) {
                    continue;
                }
                let over = source[(sy * side + sx) as usize];
                let alpha = over.alpha();
                if alpha == 0 {
                    continue;
                }
                let index = (ty * target_width + tx) as usize;
                if alpha == 255 {
                    destination[index] = over;
                    continue;
                }
                let under = destination[index];
                let keep = 255 - u16::from(alpha);
                let mix = |o: u8, u: u8| (u16::from(o) + (u16::from(u) * keep + 127) / 255).min(255) as u8;
                let alpha = mix(alpha, under.alpha());
                // premultiplied なので色は不透明度を超えない（丸めの誤差を抑える）．
                let blended = PremultipliedColorU8::from_rgba(
                    mix(over.red(), under.red()).min(alpha),
                    mix(over.green(), under.green()).min(alpha),
                    mix(over.blue(), under.blue()).min(alpha),
                    alpha,
                );
                if let Some(blended) = blended {
                    destination[index] = blended;
                }
            }
        }
    }
}

/// 盤を 1 枚の画像に描く．大きさは «セル数 × 1 セルの画素数» にぴったり合う．
pub fn render_board(scene: &BoardScene, cell: CellPixels) -> Pixmap {
    let size = scene.size;
    let (width, height) = board_pixel_size(cell, size);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero board image dimensions");
    pixmap.fill(Color::from_rgba8(BG.0, BG.1, BG.2, 255));
    let geometry = Geometry::new(cell, size);
    let (cw, ch) = (geometry.cw, geometry.ch);
    let slot_width = f32::from(CELL_WIDTH - 1) * cw;
    let grid_top = ch;
    let grid_height = size.rows as f32 * f32::from(CELL_HEIGHT) * ch;

    // 盤の板．左の列の枠の左端から右の列の枠の右端まで．
    let board_width = (size.cols as f32 * f32::from(CELL_WIDTH) - 1.0) * cw;
    if let Some(path) = round_rect(0.5, grid_top + 0.5, board_width - 1.0, grid_height - 1.0, ch * 0.4) {
        fill(&mut pixmap, &path, CELL_BG, 255);
        stroke(&mut pixmap, &path, CELL_EDGE, 255, 1.5);
    }

    // 選択中・ヒントの列: 列の枠を少し明るくして縁を付ける（文字の描画と同じくヒントが優先）．
    let column_mark = |col: usize| -> Option<Rgb> {
        if scene.hinted.contains(&col) {
            Some(YELLOW)
        } else if scene.selected == Some(col) {
            Some(ACCENT)
        } else {
            None
        }
    };
    let frame_width = (cw * 0.3).max(2.0);
    for col in 0..size.cols {
        let Some(mark) = column_mark(col) else {
            continue;
        };
        let x = col as f32 * f32::from(CELL_WIDTH) * cw;
        let inset = frame_width / 2.0;
        if let Some(path) = round_rect(x + inset, grid_top + inset, slot_width - frame_width, grid_height - frame_width, ch * 0.4) {
            fill(&mut pixmap, &path, lerp(CELL_BG, mark, 0.14), 255);
            stroke(&mut pixmap, &path, mark, 255, frame_width);
        }
    }

    // 穴と円盤．同じ見た目の穴（縁の色・太さと円盤）は 1 度だけ小さな画像に描き，各セルへ重ねる．
    // 中心の小数部はどのセルでも同じなので，直接描いたときと同じ画素になる．
    let disc_radius = geometry.disc_radius();
    let mut sprites: Vec<(SpriteKey, Sprite)> = Vec::new();
    for row in 0..size.rows {
        for col in 0..size.cols {
            let cell = Cell::new(col, row);
            let (cx, cy) = geometry.center(cell);
            let winning = scene.winning.contains(&cell);
            let key = SpriteKey {
                rim: if winning { DANGER } else { column_mark(col).unwrap_or(CELL_EDGE) },
                wide_rim: winning,
                disc: scene.disc_at(cell),
                fraction: ((cx.fract() * 64.0) as u8, (cy.fract() * 64.0) as u8),
            };
            let index = match sprites.iter().position(|(existing, _)| *existing == key) {
                Some(index) => index,
                None => {
                    sprites.push((key, Sprite::new(&geometry, key, cx.fract(), cy.fract(), disc_radius)));
                    sprites.len() - 1
                }
            };
            sprites[index].1.blend_onto(&mut pixmap, cx.floor() as i32, cy.floor() as i32);
        }
    }

    // 予告の円盤: 予告の行に，背景へ寄せた色の円盤と円盤の色の縁．
    if let Some((col, disc)) = scene.preview {
        let cx = geometry.column_x(col);
        let radius = (ch * 0.42).min(disc_radius);
        if let Some(path) = circle(cx, ch / 2.0, radius) {
            fill(&mut pixmap, &path, preview_color(disc), 255);
            stroke(&mut pixmap, &path, disc_color(disc), 170, (radius * 0.18).max(1.0));
        }
    }

    // 落ちている円盤．盤の上（予告の行）から落ちる先の穴まで．
    if let Some(falling) = scene.falling {
        let cx = geometry.column_x(falling.cell.col);
        let lowest = geometry.row_y(0.0);
        let cy = geometry.row_y(falling.visible_row()).clamp(disc_radius, lowest);
        draw_disc(&mut pixmap, cx, cy, disc_radius, disc_color(falling.disc));
    }

    // 勝ちの線: 4 つの中心を貫く DANGER の線（端は丸め）．
    if let (Some(&first), Some(&last)) = (scene.winning.first(), scene.winning.last()) {
        let (x0, y0) = geometry.center(first);
        let (x1, y1) = geometry.center(last);
        let mut builder = PathBuilder::new();
        builder.move_to(x0, y0);
        builder.line_to(x1, y1);
        if let Some(path) = builder.finish() {
            let width = (geometry.hole * 0.36).max(3.0);
            stroke(&mut pixmap, &path, shade(DANGER, -60), 140, width + 4.0);
            stroke(&mut pixmap, &path, DANGER, 255, width);
        }
    }
    pixmap
}

/// 画像のキャッシュ鍵．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BoardImageKey {
    pub scene: BoardScene,
    pub cell_pixels: CellPixels,
}

/// 盤の画像と protocol のキャッシュ．
pub struct BoardImageCache {
    images: ImageCache<BoardImageKey>,
}

impl Default for BoardImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl BoardImageCache {
    pub fn new() -> Self {
        Self {
            images: ImageCache::new(CACHE_LIMIT),
        }
    }

    /// これまでに画像と protocol を作った回数．
    pub fn build_count(&self) -> usize {
        self.images.build_count()
    }

    pub fn len(&self) -> usize {
        self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub fn clear(&mut self) {
        self.images.clear();
    }

    /// 盤の protocol を返す．同じ鍵の protocol があれば作り直さない．
    pub fn protocol(&mut self, detection: &GraphicsDetection, scene: &BoardScene) -> Option<&Protocol> {
        let (columns, rows) = scene.cells_size();
        self.images.protocol(
            detection,
            Size::new(columns, rows),
            |cell_pixels| BoardImageKey {
                scene: scene.clone(),
                cell_pixels,
            },
            |cell_pixels| render_board(scene, cell_pixels),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DEFAULT_COLS, DEFAULT_ROWS, Game, MAX_COLS, MAX_ROWS, MIN_COLS, MIN_ROWS, Side};
    use crate::graphics::{GraphicsMode, GraphicsReason};
    use std::time::Instant;
    use term_graphics::image_cache::pixmap_to_image;

    const CELL: CellPixels = CellPixels::new(9, 20);
    const CELLS: [CellPixels; 4] = [CELL, CellPixels::new(8, 16), CellPixels::new(10, 21), CellPixels::new(7, 15)];

    fn sizes() -> [BoardSize; 3] {
        [
            BoardSize::new(MIN_COLS, MIN_ROWS).unwrap(),
            BoardSize::new(DEFAULT_COLS, DEFAULT_ROWS).unwrap(),
            BoardSize::new(MAX_COLS, MAX_ROWS).unwrap(),
        ]
    }

    fn rgb_at(pixmap: &Pixmap, x: u32, y: u32) -> Rgb {
        let pixel = pixmap.pixel(x, y).expect("pixel inside the image");
        (pixel.red(), pixel.green(), pixel.blue())
    }

    /// セルの矩形（画像の左上からのセル単位）の中の画素．
    fn cells_pixels(pixmap: &Pixmap, cell: CellPixels, area: Rect) -> Vec<Rgb> {
        let (cw, ch) = (u32::from(cell.width), u32::from(cell.height));
        let (x0, y0) = (u32::from(area.x) * cw, u32::from(area.y) * ch);
        let (x1, y1) = (u32::from(area.right()) * cw, u32::from(area.bottom()) * ch);
        (y0..y1.min(pixmap.height()))
            .flat_map(|y| (x0..x1.min(pixmap.width())).map(move |x| (x, y)))
            .map(|(x, y)| rgb_at(pixmap, x, y))
            .collect()
    }

    /// 円盤を並べた盤（下の 2 行を交互に埋める）．
    fn scene_with_discs(size: BoardSize) -> BoardScene {
        let mut scene = BoardScene::empty(size);
        for col in 0..size.cols {
            scene.set(Cell::new(col, 0), Some(if col % 2 == 0 { Disc::Red } else { Disc::Yellow }));
            if col % 3 == 0 {
                scene.set(Cell::new(col, 1), Some(Disc::Yellow));
            }
        }
        scene
    }

    #[test]
    fn image_size_is_cells_times_cell_pixels_for_every_board_size() {
        for cell in CELLS {
            for size in sizes() {
                let pixmap = render_board(&BoardScene::empty(size), cell);
                let (columns, rows) = board_cells(size);
                assert_eq!((columns, rows), (size.cols as u16 * 6, size.rows as u16 * 2 + 1));
                assert_eq!(pixmap.width(), u32::from(columns) * u32::from(cell.width), "{cell:?} {size:?}");
                assert_eq!(pixmap.height(), u32::from(rows) * u32::from(cell.height), "{cell:?} {size:?}");
                assert_eq!(pixmap_to_image(pixmap).dimensions(), board_pixel_size(cell, size));
            }
        }
    }

    #[test]
    fn cells_with_discs_have_the_disc_colour_and_empty_cells_do_not() {
        for cell in CELLS {
            for size in sizes() {
                let scene = scene_with_discs(size);
                let pixmap = render_board(&scene, cell);
                for row in 0..size.rows {
                    for col in 0..size.cols {
                        let at = Cell::new(col, row);
                        let pixels = cells_pixels(&pixmap, cell, slot_cells(size, at));
                        for disc in [Disc::Red, Disc::Yellow] {
                            assert_eq!(
                                pixels.contains(&disc_color(disc)),
                                scene.disc_at(at) == Some(disc),
                                "{cell:?} {size:?} {at:?} {disc:?}"
                            );
                        }
                        if scene.disc_at(at).is_none() {
                            assert!(pixels.contains(&HOLE), "{cell:?} {size:?} {at:?} has no hole");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn selected_and_hinted_columns_have_their_edge_colours() {
        for cell in CELLS {
            let size = BoardSize::default();
            let mut scene = BoardScene::empty(size);
            let plain = render_board(&scene, cell);
            scene.selected = Some(2);
            scene.hinted = vec![5];
            let pixmap = render_board(&scene, cell);
            let column = |col: usize| Rect::new(col as u16 * CELL_WIDTH, 1, CELL_WIDTH - 1, size.rows as u16 * CELL_HEIGHT);
            for col in 0..size.cols {
                let pixels = cells_pixels(&pixmap, cell, column(col));
                assert_eq!(pixels.contains(&ACCENT), col == 2, "{cell:?} ACCENT in column {col}");
                assert_eq!(pixels.contains(&YELLOW), col == 5, "{cell:?} YELLOW in column {col}");
            }
            let all = Rect::new(0, 0, size.cols as u16 * CELL_WIDTH, size.rows as u16 * CELL_HEIGHT + 1);
            let plain_pixels = cells_pixels(&plain, cell, all);
            assert!(!plain_pixels.contains(&ACCENT) && !plain_pixels.contains(&YELLOW), "{cell:?}");
        }
    }

    #[test]
    fn winning_line_is_danger_through_the_four_centres() {
        let size = BoardSize::default();
        // 右上がりの斜めに 4 つ．
        let mut game = Game::new(size, Side::Human);
        for column in [0, 1, 1, 2, 2, 3, 2, 3, 3, 6, 3] {
            game.play(column).unwrap();
        }
        let Some(Outcome::Win { cells, .. }) = game.outcome() else {
            panic!("no win");
        };
        for cell in CELLS {
            let mut scene = BoardScene::empty(size);
            for row in 0..size.rows {
                for col in 0..size.cols {
                    scene.set(Cell::new(col, row), game.disc_at(Cell::new(col, row)));
                }
            }
            let plain = render_board(&scene, cell);
            scene.winning = cells.clone();
            scene.winning.sort();
            let pixmap = render_board(&scene, cell);
            assert_eq!(scene.winning.len(), 4);
            for &at in &scene.winning {
                let (cx, cy) = cell_center(cell, size, at);
                assert_eq!(rgb_at(&pixmap, cx as u32, cy as u32), DANGER, "{cell:?} centre of {at:?}");
            }
            // 線の中点（隣り合う中心の間）も DANGER．
            let (a, b) = (cell_center(cell, size, scene.winning[0]), cell_center(cell, size, scene.winning[1]));
            assert_eq!(rgb_at(&pixmap, ((a.0 + b.0) / 2.0) as u32, ((a.1 + b.1) / 2.0) as u32), DANGER);
            let all = Rect::new(0, 0, size.cols as u16 * CELL_WIDTH, size.rows as u16 * CELL_HEIGHT + 1);
            assert!(!cells_pixels(&plain, cell, all).contains(&DANGER), "{cell:?}");
            // 勝ちでないセルの穴の縁は DANGER にならない．
            let other = Cell::new(6, 0);
            assert!(!cells_pixels(&pixmap, cell, slot_cells(size, other)).contains(&DANGER), "{cell:?}");
        }
    }

    #[test]
    fn preview_disc_appears_in_the_preview_row_of_its_column() {
        for cell in CELLS {
            let size = BoardSize::default();
            let mut scene = BoardScene::empty(size);
            scene.preview = Some((4, Disc::Yellow));
            let pixmap = render_board(&scene, cell);
            for col in 0..size.cols {
                let pixels = cells_pixels(&pixmap, cell, preview_cells(col));
                assert_eq!(pixels.contains(&preview_color(Disc::Yellow)), col == 4, "{cell:?} column {col}");
            }
            let empty = render_board(&BoardScene::empty(size), cell);
            assert!(!cells_pixels(&empty, cell, preview_cells(4)).contains(&preview_color(Disc::Yellow)));
        }
    }

    #[test]
    fn falling_progress_changes_pixels_and_key_and_the_same_state_keeps_the_key() {
        let size = BoardSize::default();
        let target = Cell::new(3, 0);
        let mut start = BoardScene::empty(size);
        start.falling = Some(FallingScene {
            cell: target,
            disc: Disc::Red,
            position: fall_position(size.rows as f32),
        });
        let mut end = start.clone();
        end.falling.as_mut().unwrap().position = fall_position(0.0);
        assert_ne!(render_board(&start, CELL).data(), render_board(&end, CELL).data());
        let key = |scene: &BoardScene| BoardImageKey {
            scene: scene.clone(),
            cell_pixels: CELL,
        };
        assert_ne!(key(&start), key(&end));
        assert_eq!(key(&start), key(&start.clone()));
        assert_eq!(fall_position(2.51), fall_position(2.49), "nearby positions share one image");

        // 始めは予告の行に円盤の色があり，落ちる先の穴には無い．終わりは逆．
        let red = disc_color(Disc::Red);
        let start_pixels = render_board(&start, CELL);
        let end_pixels = render_board(&end, CELL);
        assert!(cells_pixels(&start_pixels, CELL, preview_cells(3)).contains(&red));
        assert!(!cells_pixels(&start_pixels, CELL, slot_cells(size, target)).contains(&red));
        assert!(!cells_pixels(&end_pixels, CELL, preview_cells(3)).contains(&red));
        assert!(cells_pixels(&end_pixels, CELL, slot_cells(size, target)).contains(&red));
    }

    #[test]
    fn scene_from_app_follows_the_game() {
        let mut app = App::new();
        app.first = Side::Human;
        app.start();
        app.cursor = 2;
        assert!(app.human_can_act());
        let scene = BoardScene::from_app(&app);
        assert_eq!(scene.selected, Some(2));
        assert_eq!(scene.preview, Some((2, app.game.disc_for(Side::Human))));
        assert_eq!(scene.falling, None);
        assert_eq!(scene, BoardScene::from_app(&app));

        app.on_key(ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Enter));
        let scene = BoardScene::from_app(&app);
        let falling = scene.falling.expect("falling after dropping");
        assert_eq!(falling.cell, Cell::new(2, 0));
        assert_eq!(scene.disc_at(Cell::new(2, 0)), None, "the falling cell is drawn by the falling disc");
        assert_eq!(scene.preview, None);
    }

    #[test]
    fn cache_builds_once_per_key() {
        let mut detection = GraphicsDetection {
            mode: GraphicsMode::Kitty,
            cell_pixels: Some(CELL),
            reason: GraphicsReason::QueryUnavailable,
        };
        let mut cache = BoardImageCache::new();
        let one = scene_with_discs(BoardSize::default());
        assert!(cache.protocol(&GraphicsDetection::default(), &one).is_none());
        assert_eq!(cache.build_count(), 0);
        assert!(cache.protocol(&detection, &one).is_some());
        assert!(cache.protocol(&detection, &one.clone()).is_some());
        assert_eq!(cache.build_count(), 1, "rebuilt for the same scene");
        let mut two = one.clone();
        two.selected = Some(1);
        assert!(cache.protocol(&detection, &two).is_some());
        assert_eq!(cache.build_count(), 2);
        detection.cell_pixels = Some(CELLS[1]);
        assert!(cache.protocol(&detection, &two).is_some());
        assert_eq!((cache.build_count(), cache.len()), (3, 1));
    }

    fn filled_max_scene() -> BoardScene {
        let size = BoardSize::new(MAX_COLS, MAX_ROWS).unwrap();
        let mut scene = BoardScene::empty(size);
        for row in 0..size.rows {
            for col in 0..size.cols {
                scene.set(Cell::new(col, row), Some(if (row + col) % 2 == 0 { Disc::Red } else { Disc::Yellow }));
            }
        }
        scene.selected = Some(4);
        scene.hinted = vec![7];
        scene.winning = vec![Cell::new(0, 0), Cell::new(1, 1), Cell::new(2, 2), Cell::new(3, 3)];
        scene
    }

    /// 盤の画像を PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
    #[test]
    #[ignore]
    fn board_image_png_export() {
        let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
            println!("UI_IMAGE_PNG_DIR is not set; nothing written");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let size = BoardSize::default();

        let mut game = Game::new(size, Side::Human);
        for column in [3, 3, 2, 4] {
            game.play(column).unwrap();
        }
        let from_game = |game: &Game| {
            let mut scene = BoardScene::empty(game.size);
            for row in 0..game.size.rows {
                for col in 0..game.size.cols {
                    scene.set(Cell::new(col, row), game.disc_at(Cell::new(col, row)));
                }
            }
            scene
        };
        let mut play = from_game(&game);
        play.selected = Some(1);
        play.hinted = vec![4];
        play.preview = Some((1, Disc::Red));

        let mut falling = from_game(&game);
        falling.falling = Some(FallingScene {
            cell: Cell::new(1, 0),
            disc: Disc::Red,
            position: fall_position(3.3),
        });

        let mut won = Game::new(size, Side::Human);
        for column in [0, 1, 1, 2, 2, 3, 2, 3, 3, 6, 3] {
            won.play(column).unwrap();
        }
        let mut win = from_game(&won);
        if let Some(Outcome::Win { cells, .. }) = won.outcome() {
            win.winning = cells;
            win.winning.sort();
        }

        let mut small_game = Game::new(BoardSize::new(MIN_COLS, MIN_ROWS).unwrap(), Side::Human);
        for column in [0, 1, 1, 2, 3] {
            small_game.play(column).unwrap();
        }
        let mut small = from_game(&small_game);
        small.selected = Some(2);
        small.preview = Some((2, Disc::Yellow));

        for (name, scene) in [
            ("board_play_9x20.png", play),
            ("board_falling_9x20.png", falling),
            ("board_win_9x20.png", win),
            ("board_small_9x20.png", small),
            ("board_max_9x20.png", filled_max_scene()),
        ] {
            let path = dir.join(name);
            pixmap_to_image(render_board(&scene, CELL)).save(&path).unwrap();
            println!("wrote {}", path.display());
        }
    }

    /// 盤の画像 1 回の作成時間（1 セル 9×20 画素，最大の盤）．円盤で埋まった状態と落下中．release で 2 ms 以内．
    #[test]
    #[ignore]
    fn board_image_render_time() {
        let filled = filled_max_scene();
        let mut falling = filled.clone();
        let target = Cell::new(5, MAX_ROWS - 1);
        falling.set(target, None);
        falling.winning.clear();
        falling.falling = Some(FallingScene {
            cell: target,
            disc: Disc::Red,
            position: fall_position(MAX_ROWS as f32 - 0.5),
        });
        for (name, scene) in [("filled", filled), ("falling", falling)] {
            let runs = 300_u32;
            for _ in 0..20 {
                std::hint::black_box(render_board(&scene, CELL));
            }
            let started = Instant::now();
            for _ in 0..runs {
                std::hint::black_box(pixmap_to_image(render_board(std::hint::black_box(&scene), CELL)));
            }
            let elapsed = started.elapsed() / runs;
            let (width, height) = board_pixel_size(CELL, scene.size);
            println!(
                "board image {name} {}x{} ({width}x{height} px): {:.3} ms per image",
                scene.size.cols,
                scene.size.rows,
                elapsed.as_secs_f64() * 1000.0
            );
            if !cfg!(debug_assertions) {
                assert!(elapsed.as_secs_f64() < 0.002, "board image {name} took {elapsed:?}");
            }
        }
    }
}
