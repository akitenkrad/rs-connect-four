//! 可変盤の四目並べをターミナルへ描画する．
//!
//! 端末が画像を出せるときは，盤（[`board_image`]）とタイトルロゴ（[`title_image`]）を画像で描く．
//! 画像を使わないとき（`--graphics off`・テストの `TestBackend`）は文字で描く．

pub mod board_image;
pub mod title_image;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap},
};
use term_graphics::image_cache::{ImageRegions, place_image};

use crate::ai::evaluation_label as hint_label;
use crate::app::{Analysis, App, Hint, Screen};
use crate::build_info;
use crate::game::{BoardSize, Cell, DEFAULT_COLS, DEFAULT_ROWS, Disc, Evaluation, Outcome, Side, column_name};
use crate::i18n::Msg;

type Rgb = (u8, u8, u8);

const BG: Rgb = (16, 16, 26);
const CELL_BG: Rgb = (35, 35, 57);
const CELL_EDGE: Rgb = (65, 65, 92);
const DIM: Rgb = (110, 110, 140);
const TEXT: Rgb = (222, 222, 236);
const ACCENT: Rgb = (120, 200, 255);
const RED: Rgb = (165, 150, 255);
const YELLOW: Rgb = (64, 194, 156);
const DANGER: Rgb = (255, 88, 110);
const PURPLE: Rgb = (165, 150, 255);

const CELL_WIDTH: u16 = 6;
const CELL_HEIGHT: u16 = 2;
const SIDE_WIDTH: u16 = 28;

/// 既定の 7×6 盤に必要な端末幅．
pub const MIN_WIDTH: u16 = required_terminal_size(BoardSize {
    cols: DEFAULT_COLS,
    rows: DEFAULT_ROWS,
})
.0;
/// 既定の 7×6 盤に必要な端末高．
pub const MIN_HEIGHT: u16 = required_terminal_size(BoardSize {
    cols: DEFAULT_COLS,
    rows: DEFAULT_ROWS,
})
.1;

/// About 画面は盤の大きさによらず 80×24 で読めるようにする．
pub const ABOUT_MIN_WIDTH: u16 = 80;
/// About 画面の最小端末高．
pub const ABOUT_MIN_HEIGHT: u16 = 24;

/// 盤面，サイドパネル，操作案内が収まる最小端末サイズを返す．
pub const fn required_terminal_size(size: BoardSize) -> (u16, u16) {
    let board_width = size.cols as u16 * CELL_WIDTH + SIDE_WIDTH + 2;
    let board_height = size.rows as u16 * CELL_HEIGHT + 12;
    (max_u16(64, board_width), max_u16(20, board_height))
}

const fn max_u16(left: u16, right: u16) -> u16 {
    if left > right { left } else { right }
}

fn color(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

fn fg(rgb: Rgb) -> Style {
    Style::new().fg(color(rgb))
}

fn shade(rgb: Rgb, delta: i16) -> Rgb {
    let shift = |component: u8| (i16::from(component) + delta).clamp(0, 255) as u8;
    (shift(rgb.0), shift(rgb.1), shift(rgb.2))
}

fn disc_color(disc: Disc) -> Rgb {
    match disc {
        Disc::Red => RED,
        Disc::Yellow => YELLOW,
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    )
}

fn panel(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(DIM))
        .title(Span::styled(title, fg(TEXT).add_modifier(Modifier::BOLD)))
}

fn key(label: &str) -> Span<'static> {
    Span::styled(
        format!(" {label} "),
        Style::new().fg(color(BG)).bg(color(ACCENT)).add_modifier(Modifier::BOLD),
    )
}

/// 現在のアプリケーション状態を描画する．
pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(color(BG)).fg(color(TEXT))), area);
    let (required_width, required_height) = if app.screen == Screen::About {
        (ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT)
    } else {
        required_terminal_size(app.game.size)
    };
    if area.width < required_width || area.height < required_height {
        let message = app.lang.resize(required_width, required_height, area.width, area.height);
        frame.render_widget(Paragraph::new(message).alignment(Alignment::Center), centered(area, area.width, 3));
        return;
    }

    let image_area = match app.screen {
        Screen::Title => draw_title(frame, app, area),
        Screen::About => {
            draw_about(frame, app, area);
            None
        }
        Screen::Playing | Screen::GameOver => draw_game(frame, app, area),
    };
    draw_particles(frame.buffer_mut(), app, area, &ImageRegions::from(image_area));
    if app.screen == Screen::GameOver {
        let (_, _, side, _) = game_layout(area);
        let (result, _) = game_over_side_layout(app, side);
        draw_result(frame, app, result);
    }
}

/// 画像を使えるか（画像方式が決まっていて，1 セルの画素数が分かっている）．
fn graphics_enabled(app: &App) -> bool {
    app.graphics.mode != crate::graphics::GraphicsMode::Off && app.graphics.cell_pixels.is_some()
}

/// タイトル画面を描く．ロゴを画像で描いたときはその領域を返す．
fn draw_title(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let [top, logo, subtitle, menu, footer, bottom] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(3),
        Constraint::Length(2),
        Constraint::Length(10),
        Constraint::Length(2),
        Constraint::Fill(1),
    ])
    .areas(area);
    let _ = (top, bottom);
    let logo_lines = vec![
        Line::styled("●  ●  ●  ●    CONNECT FOUR", fg(RED).add_modifier(Modifier::BOLD)),
        Line::styled("  ●  ●  ●  ●  DROP · ALIGN · WIN", fg(YELLOW).add_modifier(Modifier::BOLD)),
        Line::styled("●  ●  ●  ●", fg(ACCENT)),
    ];
    let logo_image = draw_title_image(frame, app, logo);
    if logo_image.is_none() {
        frame.render_widget(Paragraph::new(logo_lines).alignment(Alignment::Center), logo);
    }
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled("rs-connect-four", fg(TEXT).add_modifier(Modifier::BOLD)),
            Line::styled(Msg::TitleSubtitle.text(app.lang), fg(DIM)),
        ])
        .alignment(Alignment::Center),
        subtitle,
    );
    let row = |button: &str, label: &str, value: String| {
        Line::from(vec![
            Span::raw("  "),
            key(button),
            Span::styled(format!("  {label:<12} "), fg(DIM)),
            Span::styled(value, fg(TEXT).add_modifier(Modifier::BOLD)),
        ])
    };
    let first = app.first.label(app.lang);
    let lines = vec![
        row("Enter", Msg::StartGame.text(app.lang), String::new()),
        row("d", Msg::Difficulty.text(app.lang), app.difficulty.label(app.lang).into()),
        row("f", Msg::First.text(app.lang), first.into()),
        row(
            "z",
            Msg::BoardSize.text(app.lang),
            format!("{}×{}", app.game.size.cols, app.game.size.rows),
        ),
        row("l", Msg::Language.text(app.lang), app.lang.label().into()),
        Line::from(vec![
            Span::raw("  "),
            key("q"),
            Span::styled(format!("  {:<12} ", Msg::Quit.text(app.lang)), fg(DIM)),
            key("a"),
            Span::styled(format!("  {}", Msg::About.text(app.lang)), fg(DIM)),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines).block(panel(&format!(" {} ", Msg::Settings.text(app.lang))).padding(Padding::vertical(1))),
        centered(menu, 56, 10),
    );
    if (app.frame / 18).is_multiple_of(2) {
        frame.render_widget(
            Paragraph::new(Span::styled(Msg::StartPrompt.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
            footer,
        );
    }
    frame.render_widget(
        Paragraph::new(Span::styled(build_info::short_version(), fg(DIM))).alignment(Alignment::Right),
        Rect::new(area.x, area.bottom().saturating_sub(1), area.width.saturating_sub(1), 1),
    );
    logo_image
}

/// タイトルロゴを画像で置く．画像を使えないときやロゴの領域が足りないときは何もせず `None` を返す（文字のロゴで描く）．
fn draw_title_image(frame: &mut Frame, app: &App, logo: Rect) -> Option<Rect> {
    if !graphics_enabled(app) {
        return None;
    }
    let rect = title_image::logo_area(logo)?;
    let mut cache = app.title_images.borrow_mut();
    let protocol = cache.protocol(&app.graphics, rect.width, rect.height)?;
    Some(place_image(frame.buffer_mut(), protocol, rect))
}

fn draw_about(frame: &mut Frame, app: &App, area: Rect) {
    let heading = |message: Msg| Line::styled(message.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD));
    let text = |message: Msg| Line::styled(format!("  {}", message.text(app.lang)), fg(TEXT));
    let lines = vec![
        Line::styled(Msg::AboutDescription.text(app.lang), fg(TEXT).add_modifier(Modifier::BOLD)),
        Line::raw(""),
        heading(Msg::AboutRules),
        text(Msg::AboutRuleDrop),
        text(Msg::AboutRuleWin),
        heading(Msg::AboutEvaluation),
        text(Msg::AboutEvalProved),
        text(Msg::AboutEvalScore),
        text(Msg::AboutEvalPending),
        heading(Msg::AboutDifficulty),
        text(Msg::AboutEasy),
        text(Msg::AboutNormal),
        text(Msg::AboutStrong),
        text(Msg::AboutCommon),
        heading(Msg::AboutControls),
        text(Msg::AboutControlPlay),
        text(Msg::AboutControlGame),
        text(Msg::AboutControlTitle),
        Line::raw(""),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutVersion.text(app.lang)), fg(DIM)),
            Span::styled(build_info::short_version(), fg(TEXT)),
        ]),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutRepository.text(app.lang)), fg(DIM)),
            Span::styled(env!("CARGO_PKG_REPOSITORY"), fg(TEXT)),
        ]),
    ];
    let title = format!(" {} ", Msg::About.text(app.lang));
    let block = panel(&title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [content, footer] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), content);
    frame.render_widget(
        Paragraph::new(Span::styled(Msg::AboutBack.text(app.lang), fg(ACCENT))).alignment(Alignment::Center),
        footer,
    );
}

/// 対局画面を描く．盤を画像で描いたときはその領域を返す．
fn draw_game(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let (status, board, side, help) = game_layout(area);
    draw_status(frame, app, status);
    let board_image = draw_board(frame, app, board);
    if app.screen == Screen::GameOver {
        let (_, log) = game_over_side_layout(app, side);
        draw_move_log(frame, app, log);
    } else {
        draw_side(frame, app, side);
    }
    draw_help(frame, app, help);
    board_image
}

fn game_layout(area: Rect) -> (Rect, Rect, Rect, Rect) {
    let [status, middle, help] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1), Constraint::Length(4)]).areas(area);
    let [board, side] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(SIDE_WIDTH)]).areas(middle);
    (status, board, side, help)
}

fn game_over_side_layout(app: &App, area: Rect) -> (Rect, Rect) {
    let result_height = 4 + result_key_lines(app, area.width.saturating_sub(2)).len() as u16;
    let [result, log] = Layout::vertical([Constraint::Length(result_height), Constraint::Fill(1)]).areas(area);
    (result, log)
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = vec![Span::styled(
        " CONNECT FOUR ",
        Style::new().fg(color(BG)).bg(color(ACCENT)).add_modifier(Modifier::BOLD),
    )];
    if let Some(replay) = app.replay() {
        let state = if replay.position == replay.record.moves.len() {
            Msg::Finished.text(app.lang)
        } else if replay.paused {
            Msg::Paused.text(app.lang)
        } else {
            Msg::Playing.text(app.lang)
        };
        spans.extend([
            Span::styled(format!("  {state}"), fg(ACCENT).add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("  {}", app.lang.replay_progress(replay.position, replay.record.moves.len())),
                fg(TEXT),
            ),
            Span::styled(format!("  {} ", Msg::Speed.text(app.lang)), fg(DIM)),
            Span::styled(format!("{}ms", replay.interval.as_millis()), fg(TEXT)),
        ]);
    } else {
        let disc = app.game.disc_for(app.game.to_move);
        spans.extend([
            Span::styled(
                format!("  {}", app.lang.turn(app.side_name(app.game.to_move), disc.label(app.lang))),
                fg(disc_color(disc)).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  {} ", Msg::Difficulty.text(app.lang)), fg(DIM)),
            Span::styled(app.difficulty.label(app.lang), fg(TEXT)),
            Span::styled(format!("  {} ", Msg::Board.text(app.lang)), fg(DIM)),
            Span::styled(format!("{}×{}", app.game.size.cols, app.game.size.rows), fg(TEXT)),
        ]);
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).block(panel("")), area);
}

/// 盤を描く．画像で描いたときは «予告の行＋格子» の領域を返す（列ごとの評価の行と列の名前の行は文字のまま）．
fn draw_board(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let size = app.game.size;
    let content_width = size.cols as u16 * CELL_WIDTH;
    let content_height = size.rows as u16 * CELL_HEIGHT + 3;
    let content = centered(area, content_width, content_height);
    let evaluation_y = content.y;
    let preview_y = content.y + 1;
    let grid_y = content.y + 2;

    draw_column_evaluations(frame.buffer_mut(), app, content.x, evaluation_y);
    draw_column_names(frame.buffer_mut(), size, content.x, grid_y + size.rows as u16 * CELL_HEIGHT);

    let image = draw_board_image(frame, app, content);
    if image.is_none() {
        draw_board_text(frame.buffer_mut(), app, content.x, preview_y, grid_y);
    }
    image
}

/// 盤の画像を置く領域（`content` は評価の行から列の名前の行までの領域）．
pub fn board_image_area(content: Rect, size: BoardSize) -> Rect {
    let (columns, rows) = board_image::board_cells(size);
    Rect::new(content.x, content.y + 1, columns, rows)
}

/// 盤を画像で置く．画像を使えないときや領域が足りないときは何もせず `None` を返す（文字で描く）．
fn draw_board_image(frame: &mut Frame, app: &App, content: Rect) -> Option<Rect> {
    if !graphics_enabled(app) {
        return None;
    }
    let size = app.game.size;
    let (columns, rows) = board_image::board_cells(size);
    if content.width < columns || content.height < rows + 2 {
        return None;
    }
    let rect = board_image_area(content, size);
    let scene = board_image::BoardScene::from_app(app);
    let mut cache = app.board_images.borrow_mut();
    let protocol = cache.protocol(&app.graphics, &scene)?;
    Some(place_image(frame.buffer_mut(), protocol, rect))
}

fn draw_column_names(buffer: &mut Buffer, size: BoardSize, x: u16, y: u16) {
    for column in 0..size.cols {
        let number = if column == 9 { "0".into() } else { (column + 1).to_string() };
        buffer.set_string(
            x + column as u16 * CELL_WIDTH + 1,
            y,
            format!("{} {number}", column_name(column)),
            fg(DIM),
        );
    }
}

/// 文字で «予告の行＋格子» を描く．
fn draw_board_text(buffer: &mut Buffer, app: &App, content_x: u16, preview_y: u16, grid_y: u16) {
    let size = app.game.size;

    let winning = match app.game.outcome() {
        Some(Outcome::Win { cells, .. }) => cells,
        Some(Outcome::Draw) | None => Vec::new(),
    };
    for row in 0..size.rows {
        for column in 0..size.cols {
            let cell = Cell::new(column, row);
            let x = content_x + column as u16 * CELL_WIDTH;
            let y = grid_y + (size.rows - row - 1) as u16 * CELL_HEIGHT;
            let rect = Rect::new(x, y, CELL_WIDTH - 1, CELL_HEIGHT);
            let selected = column == app.cursor && (app.human_can_act() || app.cpu.as_ref().is_some_and(|turn| turn.showing));
            let hinted = matches!(&app.hint, Hint::Moves { columns, .. } if columns.contains(&column));
            let flashing = winning.contains(&cell) && (app.frame / 8).is_multiple_of(2);
            let edge = if flashing {
                DANGER
            } else if hinted {
                YELLOW
            } else if selected {
                ACCENT
            } else {
                CELL_EDGE
            };
            draw_cell_background(buffer, rect, edge);
            let is_falling = app.placement.as_ref().is_some_and(|placement| placement.cell == cell);
            if !is_falling && let Some(disc) = app.game.disc_at(cell) {
                draw_disc(buffer, rect.x, rect.y, disc);
            }
        }
    }

    if let Some(placement) = &app.placement {
        let visible = placement.visible_row(size.rows);
        let row_offset = ((size.rows as f32 - 1.0 - visible) * f32::from(CELL_HEIGHT)).round() as i32;
        let raw_y = i32::from(grid_y) + row_offset;
        let minimum = i32::from(preview_y);
        let maximum = i32::from(grid_y + (size.rows as u16 - 1) * CELL_HEIGHT);
        let y = raw_y.clamp(minimum, maximum) as u16;
        let x = content_x + placement.cell.col as u16 * CELL_WIDTH;
        draw_disc(buffer, x, y, placement.disc);
    } else if app.screen == Screen::Playing
        && (app.human_can_act() || app.cpu.as_ref().is_some_and(|turn| turn.showing))
        && app.game.landing_row(app.cursor).is_some()
    {
        let disc = app.game.disc_for(app.game.to_move);
        let x = content_x + app.cursor as u16 * CELL_WIDTH;
        draw_preview(buffer, x, preview_y, disc);
    }
}

fn draw_column_evaluations(buffer: &mut Buffer, app: &App, x: u16, y: u16) {
    if !app.show_evaluation {
        let message = match &app.hint {
            Hint::Thinking => Msg::HintThinking.text(app.lang).to_string(),
            Hint::Moves { evaluation, .. } => hint_label(*evaluation, app.lang).to_string(),
            Hint::None => app.message.clone(),
        };
        buffer.set_string(x, y, message, fg(DIM));
        return;
    }
    for column in 0..app.game.size.cols {
        if app.game.landing_row(column).is_none() {
            continue;
        }
        let label = match &app.analysis {
            Analysis::Thinking { .. } => "…".to_string(),
            Analysis::Ready(result) => result
                .evaluations
                .get(column)
                .copied()
                .flatten()
                .map_or_else(|| "?".into(), |evaluation| evaluation_label(evaluation, app)),
            Analysis::Idle => "?".into(),
        };
        let style = match app
            .evaluation_result()
            .and_then(|result| result.evaluations.get(column))
            .copied()
            .flatten()
        {
            Some(Evaluation::Win(_)) => fg(YELLOW),
            Some(Evaluation::Loss(_)) => fg(DANGER),
            Some(Evaluation::Score(_)) => fg(ACCENT),
            Some(Evaluation::Unknown) | None => fg(DIM),
        }
        .add_modifier(Modifier::BOLD);
        buffer.set_string(x + column as u16 * CELL_WIDTH, y, label, style);
    }
}

fn evaluation_label(evaluation: Evaluation, app: &App) -> String {
    match evaluation {
        Evaluation::Win(turns) => app.lang.evaluation(Msg::EvalWin, turns),
        Evaluation::Loss(turns) => app.lang.evaluation(Msg::EvalLoss, turns),
        Evaluation::Score(score) => format!("{score:+}"),
        Evaluation::Unknown => "?".into(),
    }
}

fn draw_cell_background(buffer: &mut Buffer, area: Rect, edge: Rgb) {
    for dy in 0..area.height {
        for dx in 0..area.width {
            let is_top = dy == 0;
            let is_left = dx == 0;
            let is_right = dx + 1 == area.width;
            let is_bottom = dy + 1 == area.height;
            let background = if is_top || is_left {
                shade(edge, 22)
            } else if is_right || is_bottom {
                shade(edge, -30)
            } else {
                CELL_BG
            };
            buffer[(area.x + dx, area.y + dy)].set_char(' ').set_bg(color(background));
        }
    }
}

fn draw_disc(buffer: &mut Buffer, x: u16, y: u16, disc: Disc) {
    let base = disc_color(disc);
    for dx in 1..4 {
        buffer[(x + dx, y)].set_char(' ').set_bg(color(shade(base, 28)));
        buffer[(x + dx, y + 1)].set_char(' ').set_bg(color(shade(base, -24)));
    }
}

fn draw_preview(buffer: &mut Buffer, x: u16, y: u16, disc: Disc) {
    buffer.set_string(x + 1, y, "● ●", fg(disc_color(disc)).add_modifier(Modifier::BOLD));
}

fn draw_side(frame: &mut Frame, app: &App, area: Rect) {
    let (info, stats, log) = if app.replay().is_some() {
        let [info, log] = Layout::vertical([Constraint::Length(6), Constraint::Fill(1)]).areas(area);
        (info, None, log)
    } else {
        let [info, stats, log] = Layout::vertical([Constraint::Length(7), Constraint::Length(4), Constraint::Fill(1)]).areas(area);
        (info, Some(stats), log)
    };
    let human_disc = app.human_disc();
    let cpu_disc = human_disc.other();
    let mut info_lines = vec![
        Line::from(vec![
            Span::styled(format!(" {} ", app.side_name(Side::Human)), fg(DIM)),
            Span::styled(human_disc.label(app.lang), fg(disc_color(human_disc)).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled(format!(" {} ", app.side_name(Side::Cpu)), fg(DIM)),
            Span::styled(cpu_disc.label(app.lang), fg(disc_color(cpu_disc)).add_modifier(Modifier::BOLD)),
        ]),
    ];
    if app.replay().is_none() {
        info_lines.push(Line::from(vec![
            Span::styled(format!(" {} ", Msg::Difficulty.text(app.lang)), fg(DIM)),
            Span::styled(app.difficulty.label(app.lang), fg(TEXT)),
        ]));
        let hint = match &app.hint {
            Hint::None => format!("h: {}", Msg::Hint.text(app.lang)),
            Hint::Thinking => Msg::HintThinking.text(app.lang).into(),
            Hint::Moves { evaluation, .. } => hint_label(*evaluation, app.lang).into(),
        };
        info_lines.push(Line::styled(format!(" {hint}"), fg(ACCENT)));
    }
    info_lines.push(Line::styled(format!(" {}", app.message), fg(TEXT)));
    frame.render_widget(
        Paragraph::new(info_lines).block(panel(&format!(" {} ", Msg::Status.text(app.lang)))),
        info,
    );

    if let Some(stats) = stats {
        let stats_line = app.lang.stats(app.stats.wins, app.stats.losses, app.stats.draws);
        frame.render_widget(
            Paragraph::new(vec![Line::styled(stats_line, fg(TEXT).add_modifier(Modifier::BOLD))])
                .block(panel(&format!(" {} ", Msg::SessionScore.text(app.lang)))),
            stats,
        );
    }

    draw_move_log(frame, app, log);
}

fn draw_move_log(frame: &mut Frame, app: &App, area: Rect) {
    let rows = area.height.saturating_sub(2) as usize;
    let start = app.log.len().saturating_sub(rows);
    let lines = app.log[start..]
        .iter()
        .enumerate()
        .map(|(offset, &(side, disc, column))| {
            Line::from(vec![
                Span::styled(format!(" {:>2}. ", start + offset + 1), fg(DIM)),
                Span::styled(format!("{} ", app.side_name(side)), fg(disc_color(disc))),
                Span::styled(format!("{} {}", disc.label(app.lang), column_name(column)), fg(TEXT)),
            ])
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines).block(panel(&format!(" {} ", Msg::MoveLog.text(app.lang)))), area);
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    let (items, split): (Vec<(&str, &str)>, usize) = if app.replay().is_some() {
        (
            vec![
                ("Space", Msg::PlayPause.text(app.lang)),
                ("←→", Msg::PreviousNext.text(app.lang)),
                ("Home/End", Msg::BeginningEnd.text(app.lang)),
                ("+/-", Msg::Speed.text(app.lang)),
                ("e", Msg::Evaluation.text(app.lang)),
                ("q", Msg::End.text(app.lang)),
            ],
            3,
        )
    } else if app.screen == Screen::GameOver {
        (
            vec![
                ("Enter", Msg::NewGame.text(app.lang)),
                ("s", Msg::Save.text(app.lang)),
                ("t", Msg::Title.text(app.lang)),
                ("q", Msg::End.text(app.lang)),
            ],
            4,
        )
    } else {
        (
            vec![
                (Msg::ArrowKeys.text(app.lang), Msg::ColumnSelect.text(app.lang)),
                ("Enter", Msg::Drop.text(app.lang)),
                ("h", Msg::Hint.text(app.lang)),
                ("e", Msg::Evaluation.text(app.lang)),
                ("s", Msg::Save.text(app.lang)),
                ("n", Msg::New.text(app.lang)),
                ("t", Msg::Title.text(app.lang)),
                ("q", Msg::End.text(app.lang)),
            ],
            3,
        )
    };
    let help_line = |row: &[(&str, &str)]| {
        let mut spans = Vec::new();
        for (button, description) in row {
            spans.push(key(button));
            spans.push(Span::styled(format!(" {description} "), fg(DIM)));
        }
        Line::from(spans)
    };
    let mut lines = vec![help_line(&items[..split])];
    if split < items.len() {
        lines.push(help_line(&items[split..]));
    }
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(panel("")), area);
}

/// 紙吹雪や雨粒を描く．画像を置いた領域（`images`）には書かない．
fn draw_particles(buffer: &mut Buffer, app: &App, area: Rect, images: &ImageRegions) {
    for particle in &app.particles {
        if !(0.0..1.0).contains(&particle.x) || !(0.0..1.0).contains(&particle.y) {
            continue;
        }
        let x = area.x + (particle.x * f32::from(area.width)) as u16;
        let y = area.y + (particle.y * f32::from(area.height)) as u16;
        if x < area.right() && y < area.bottom() && buffer[(x, y)].symbol() == " " {
            images.set_char(buffer, ratatui::layout::Position::new(x, y), particle.glyph, fg(particle.color));
        }
    }
}

fn result_key_lines(app: &App, available_width: u16) -> Vec<Line<'static>> {
    let ((first_key, first_label), (second_key, second_label)) = if app.replay().is_some() {
        (("←", Msg::Back.text(app.lang)), ("q", Msg::End.text(app.lang)))
    } else {
        (("Enter", Msg::NewGame.text(app.lang)), ("t", Msg::Title.text(app.lang)))
    };
    let combined = Line::from(vec![
        key(first_key),
        Span::styled(format!(" {first_label} "), fg(DIM)),
        key(second_key),
        Span::styled(format!(" {second_label}"), fg(DIM)),
    ]);
    if combined.width() <= usize::from(available_width) {
        vec![combined]
    } else {
        vec![
            Line::from(vec![key(first_key), Span::styled(format!(" {first_label}"), fg(DIM))]),
            Line::from(vec![key(second_key), Span::styled(format!(" {second_label}"), fg(DIM))]),
        ]
    }
}

fn draw_result(frame: &mut Frame, app: &App, area: Rect) {
    let rect = area;
    let (headline, result_color) = match app.game.outcome() {
        Some(Outcome::Win { side, .. }) => {
            let disc = app.game.disc_for(side);
            (app.message.clone(), disc_color(disc))
        }
        Some(Outcome::Draw) => (app.message.clone(), PURPLE),
        None => (app.message.clone(), ACCENT),
    };
    let pulse = if (app.frame / 8).is_multiple_of(2) {
        result_color
    } else {
        shade(result_color, -70)
    };
    let mut lines = vec![
        Line::styled(headline, fg(result_color).add_modifier(Modifier::BOLD)),
        Line::styled(app.lang.moves_count(app.game.history.len()), fg(TEXT)),
    ];
    lines.extend(result_key_lines(app, area.width.saturating_sub(2)));
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).alignment(Alignment::Center).block(
            Block::bordered()
                .border_type(BorderType::Double)
                .border_style(fg(pulse))
                .style(Style::new().bg(color(BG))),
        ),
        rect,
    );
}
