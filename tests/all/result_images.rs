//! 結果画面の画像（最終局面の縮図と評価の推移の帯）の画素．

use std::path::PathBuf;

use rs_connect_four::analysis::{ESTIMATE_DEPTH, Standing, evaluation_trail};
use rs_connect_four::game::{BoardSize, Cell, Disc, Game, Outcome, Side};
use rs_connect_four::graphics::{CellPixels, GraphicsDetection, GraphicsMode, GraphicsReason};
use rs_connect_four::record::{Record, parse};
use rs_connect_four::ui::board_image::HOLE;
use rs_connect_four::ui::result_image::{
    BAND_ROWS, BandSegment, MIN_SEGMENT_PIXELS, MINI_COLUMNS, MINI_ROWS, MiniGeometry, MiniScene, NEUTRAL, ResultImageCache, band_rows,
    band_segments, band_window, render_band, render_mini, segment_span, standing_color,
};
use rs_connect_four::ui::{BG, DANGER, RED, Rgb, YELLOW, disc_color};
use term_graphics::image_cache::pixmap_to_image;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

const CELLS: [CellPixels; 4] = [
    CellPixels::new(9, 20),
    CellPixels::new(8, 16),
    CellPixels::new(10, 21),
    CellPixels::new(7, 15),
];

/// 結果の枠の内側の幅（右の列 28 − 枠 2）．
const BAND_COLUMNS: u16 = 26;

fn rgb_at(pixmap: &Pixmap, x: u32, y: u32) -> Rgb {
    let pixel = pixmap.pixel(x, y).expect("pixel inside the image");
    (pixel.red(), pixel.green(), pixel.blue())
}

fn record(name: &str) -> Record {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
    parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn final_game(record: &Record) -> Game {
    record.game_at(record.moves.len()).unwrap()
}

fn disc_for(first: Side) -> impl Fn(Side) -> Disc {
    move |side| if side == first { Disc::Red } else { Disc::Yellow }
}

#[test]
fn image_sizes_are_cells_times_cell_pixels() {
    let scene = MiniScene::final_position(&final_game(&record("standard-red-wins.c4rec")));
    let segments = vec![BandSegment { color: RED, blunder: None }; 15];
    for cell in CELLS {
        let mini = render_mini(&scene, cell, MINI_COLUMNS, MINI_ROWS);
        assert_eq!(
            (mini.width(), mini.height()),
            (
                u32::from(MINI_COLUMNS) * u32::from(cell.width),
                u32::from(MINI_ROWS) * u32::from(cell.height)
            ),
            "{cell:?}"
        );
        let band = render_band(&segments, cell, BAND_COLUMNS, BAND_ROWS);
        assert_eq!(
            (band.width(), band.height()),
            (
                u32::from(BAND_COLUMNS) * u32::from(cell.width),
                u32::from(BAND_ROWS) * u32::from(cell.height)
            ),
            "{cell:?}"
        );
        assert_eq!(
            pixmap_to_image(band).dimensions(),
            (u32::from(BAND_COLUMNS) * u32::from(cell.width), 2 * u32::from(cell.height))
        );
    }
}

#[test]
fn mini_discs_have_their_colour_and_the_winning_four_carry_a_danger_line() {
    let sizes_and_games: [(BoardSize, Side, Vec<usize>); 3] = [
        (BoardSize::default(), Side::Human, record("standard-red-wins.c4rec").moves),
        (BoardSize::new(10, 9).unwrap(), Side::Cpu, vec![4, 4, 5, 5, 6, 6, 7]),
        (BoardSize::new(4, 4).unwrap(), Side::Human, vec![0, 1, 0, 1, 0, 1, 0]),
    ];
    for (size, first, moves) in sizes_and_games {
        let mut game = Game::new(size, first);
        for column in moves {
            game.play(column).unwrap();
        }
        let Some(Outcome::Win { cells: winning, .. }) = game.outcome() else {
            panic!("the test games are won");
        };
        let scene = MiniScene::final_position(&game);
        for cell in CELLS {
            let pixmap = render_mini(&scene, cell, MINI_COLUMNS, MINI_ROWS);
            let geometry = MiniGeometry::new(size, cell, MINI_COLUMNS, MINI_ROWS);
            for row in 0..size.rows {
                for col in 0..size.cols {
                    let at = Cell::new(col, row);
                    let (cx, cy) = geometry.center(at);
                    let center = rgb_at(&pixmap, cx as u32, cy as u32);
                    let expected = if winning.contains(&at) {
                        DANGER
                    } else {
                        game.disc_at(at).map_or(HOLE, disc_color)
                    };
                    assert_eq!(center, expected, "{size:?} {cell:?} {at:?}");
                    // 円盤の左端の内側は円盤の色（勝ちの線は横の線でなければ中心付近だけを通る）．
                    if let Some(disc) = game.disc_at(at).filter(|_| geometry.radius >= 4.0) {
                        let edge = rgb_at(&pixmap, (cx - geometry.radius * 0.7) as u32, (cy - geometry.radius * 0.5) as u32);
                        if !winning.contains(&at) {
                            assert_eq!(edge, disc_color(disc), "{size:?} {cell:?} {at:?}");
                        }
                    }
                }
            }
            // 盤の外は背景．
            assert_eq!(rgb_at(&pixmap, 0, 0), BG, "{size:?} {cell:?}");
        }
    }
}

#[test]
fn an_unfinished_or_drawn_game_has_no_danger_line() {
    for game in [final_game(&record("unfinished.c4rec")), final_game(&record("small-board.c4rec")), {
        let mut game = Game::new(BoardSize::new(4, 4).unwrap(), Side::Human);
        for column in [0, 2, 1, 3, 2, 0, 3, 1, 0, 2, 1, 3, 2, 0, 3, 1] {
            game.play(column).unwrap();
        }
        game
    }] {
        let scene = MiniScene::final_position(&game);
        assert!(scene.winning.is_empty());
        let pixmap = render_mini(&scene, CELLS[0], MINI_COLUMNS, MINI_ROWS);
        assert!(!pixmap.pixels().iter().any(|p| (p.red(), p.green(), p.blue()) == DANGER));
    }
}

#[test]
fn band_segments_have_the_colour_of_their_value_and_blunders_have_a_marker() {
    let segments = [
        BandSegment { color: RED, blunder: None },
        BandSegment {
            color: NEUTRAL,
            blunder: Some(YELLOW),
        },
        BandSegment {
            color: YELLOW,
            blunder: Some(RED),
        },
        BandSegment {
            color: YELLOW,
            blunder: None,
        },
    ];
    for cell in CELLS {
        let pixmap = render_band(&segments, cell, BAND_COLUMNS, BAND_ROWS);
        let rows = band_rows(pixmap.height());
        let bar_y = ((rows.bar_top + rows.bar_bottom) / 2.0) as u32;
        let marker_y = ((rows.marker_top + rows.marker_bottom) / 2.0 + 1.0) as u32;
        for (index, segment) in segments.iter().enumerate() {
            let (left, right) = segment_span(index, segments.len(), pixmap.width());
            let center = (left + right) / 2;
            assert_eq!(rgb_at(&pixmap, center, bar_y), segment.color, "{cell:?} segment {index}");
            match segment.blunder {
                Some(tint) => assert_eq!(rgb_at(&pixmap, center, marker_y), tint, "{cell:?} marker {index}"),
                None => assert_eq!(rgb_at(&pixmap, center, marker_y), BG, "{cell:?} no marker {index}"),
            }
        }
    }
}

#[test]
fn standing_colours_follow_the_perspective_disc() {
    assert_eq!(standing_color(Standing::Ahead, Disc::Red), RED);
    assert_eq!(standing_color(Standing::Behind, Disc::Red), YELLOW);
    assert_eq!(standing_color(Standing::Ahead, Disc::Yellow), YELLOW);
    assert_eq!(standing_color(Standing::Behind, Disc::Yellow), RED);
    assert_eq!(standing_color(Standing::Even, Disc::Red), NEUTRAL);
    assert_ne!(NEUTRAL, RED);
    assert_ne!(NEUTRAL, YELLOW);
}

#[test]
fn band_colours_follow_the_trail_of_a_real_game() {
    let record = record("standard-red-wins.c4rec");
    for perspective in [Side::Human, Side::Cpu] {
        let points = evaluation_trail(record.size, record.first, &record.moves, perspective, ESTIMATE_DEPTH);
        let segments = band_segments(&points, perspective, disc_for(record.first));
        let cell = CellPixels::new(9, 20);
        let pixmap = render_band(&segments, cell, BAND_COLUMNS, BAND_ROWS);
        let rows = band_rows(pixmap.height());
        let bar_y = ((rows.bar_top + rows.bar_bottom) / 2.0) as u32;
        let marker_y = ((rows.marker_top + rows.marker_bottom) / 2.0 + 1.0) as u32;
        let perspective_disc = disc_for(record.first)(perspective);
        for (index, point) in points.iter().enumerate() {
            let (left, right) = segment_span(index, points.len(), pixmap.width());
            let center = (left + right) / 2;
            assert_eq!(
                rgb_at(&pixmap, center, bar_y),
                standing_color(point.standing, perspective_disc),
                "segment {index}"
            );
            let expected_marker = if point.blunder {
                disc_color(disc_for(record.first)(point.mover))
            } else {
                BG
            };
            assert_eq!(rgb_at(&pixmap, center, marker_y), expected_marker, "marker {index}");
        }
        // 赤（Alice）が勝つ対局: 最後の区画はどちらから見ても赤，悪手（Bob の 2 手）の印は黄．
        assert_eq!(segments.last().unwrap().color, RED);
        assert_eq!(
            segments.iter().filter_map(|segment| segment.blunder).collect::<Vec<_>>(),
            [YELLOW, YELLOW]
        );
    }
}

#[test]
fn long_trails_keep_the_last_half_width_moves_and_show_an_ellipsis() {
    let cell = CellPixels::new(9, 20);
    // 26 セル × 9 px = 234 px．最大の 90 手でも 1 区画 2 px 以上になる．
    assert!(!band_window(90, BAND_COLUMNS, cell).ellipsis);
    assert!(!band_window(90, BAND_COLUMNS, CellPixels::new(7, 15)).ellipsis);
    // 狭い帯（12 セル × 7 px = 84 px）では前を省く．
    let narrow = CellPixels::new(7, 15);
    let window = band_window(90, 12, narrow);
    assert!(window.ellipsis);
    assert_eq!(window.columns, 11);
    assert_eq!(90 - window.start, 11 * 7 / 2);
    let width = u32::from(window.columns) * 7;
    for index in 0..90 - window.start {
        let (left, right) = segment_span(index, 90 - window.start, width);
        assert!(right - left >= MIN_SEGMENT_PIXELS, "segment {index} is {left}..{right}");
    }
}

#[test]
fn cache_reuses_the_same_images() {
    let detection = GraphicsDetection {
        mode: GraphicsMode::Kitty,
        cell_pixels: Some(CellPixels::new(9, 20)),
        reason: GraphicsReason::QueryUnavailable,
    };
    let mut cache = ResultImageCache::new();
    let scene = MiniScene::final_position(&final_game(&record("standard-red-wins.c4rec")));
    let segments = vec![BandSegment { color: RED, blunder: None }; 5];
    for _ in 0..3 {
        assert!(cache.mini_protocol(&detection, &scene, MINI_COLUMNS, MINI_ROWS).is_some());
        assert!(cache.band_protocol(&detection, &segments, BAND_COLUMNS, BAND_ROWS).is_some());
    }
    assert_eq!(cache.build_count(), 2);
    let off = GraphicsDetection::default();
    assert!(cache.mini_protocol(&off, &scene, MINI_COLUMNS, MINI_ROWS).is_none());
}

/// 結果画面の画像を PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
/// 結果の枠の中と同じ並び（縮図は内側の左端，帯は縮図の下）にまとめた 1 枚を書く．
#[test]
#[ignore = "writes PNG files for visual inspection when UI_IMAGE_PNG_DIR is set"]
fn result_image_png_export() {
    let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
        println!("UI_IMAGE_PNG_DIR is not set; nothing written");
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    // 両方の側が悪手を指す対局（6 手目 CPU g が a を止めず，7 手目 人間 b が a での勝ちを逃す）．
    let blunders = Record {
        size: BoardSize::default(),
        first: Side::Human,
        names: [None, None],
        moves: vec![0, 6, 0, 6, 0, 6, 1, 6],
    };
    let records = [
        ("standard", record("standard-red-wins.c4rec")),
        ("small", record("small-board.c4rec")),
        ("blunders", blunders),
    ];
    let cell = CellPixels::new(9, 20);
    for (name, record) in records {
        let game = final_game(&record);
        let perspective = record.first;
        let points = evaluation_trail(record.size, record.first, &record.moves, perspective, ESTIMATE_DEPTH);
        println!("{name}: outcome {:?}", game.outcome().is_some());
        let mini = render_mini(&MiniScene::final_position(&game), cell, MINI_COLUMNS, MINI_ROWS);
        let band = render_band(
            &band_segments(&points, perspective, disc_for(record.first)),
            cell,
            BAND_COLUMNS,
            BAND_ROWS,
        );
        let mut sheet = Pixmap::new(u32::from(BAND_COLUMNS) * u32::from(cell.width), 8 * u32::from(cell.height)).unwrap();
        sheet.fill(tiny_skia::Color::from_rgba8(BG.0, BG.1, BG.2, 255));
        let paint = PixmapPaint::default();
        sheet.draw_pixmap(0, 0, mini.as_ref(), &paint, Transform::identity(), None);
        sheet.draw_pixmap(0, 6 * i32::from(cell.height), band.as_ref(), &paint, Transform::identity(), None);
        let path = dir.join(format!("result_{name}_9x20.png"));
        pixmap_to_image(sheet).save(&path).unwrap();
        println!("wrote {}", path.display());
    }
}
