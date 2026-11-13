**English** | [日本語](gameplay.ja.md)

# Playing rs-connect-four

## Rules

The board stands upright. Players take turns choosing a column; the disc drops to the lowest empty cell of that column. The first player plays **Red**, the second plays **Yellow**. The first to connect four discs horizontally, vertically or diagonally wins. If the board fills up first, the game is a draw.

## Board size and column names

The board can be 4 to 10 columns wide and 4 to 9 rows tall (default 7 × 6, the standard size).

- Choose a preset on the title screen with `z`: 7×6, 6×5, 5×4, 8×7, 9×7, 10×9.
- Or start with `--cols <N>` and `--rows <N>` for any size in range, e.g. `rs-connect-four --cols 8 --rows 8`.
- Columns are named by letter from the left (`a`, `b`, …) or by number from 1. Rows are never named: a move is just a column.

## Starting a game

Run `rs-connect-four` (or `cargo run --release`) to open the title screen.

| Key | Setting | Values |
|---|---|---|
| `d` | Difficulty | Easy / Normal / Strong |
| `f` | First player (plays Red) | You / CPU |
| `z` | Board size | 7×6 / 6×5 / 5×4 / 8×7 / 9×7 / 10×9 |
| `l` | Language | English / 日本語 |
| `Enter` / `Space` | Start | |
| `q` | Quit | |

## Controls during a game

| Key | Action |
|---|---|
| `←` `→` | Select a column (a preview disc is shown above it) |
| `1`-`9`, `0` | Select column 1–9, or 10 with `0` (press the same key again, or `Enter`, to drop) |
| `Enter` / `Space` | Drop a disc into the selected column |
| `h` | Hint: highlight the column the search likes best |
| `e` | Toggle the evaluation panel |
| `s` | Save the current game as a record file (see [replay](replay.md)) |
| `n` | New game |
| `t` / `Esc` | Back to the title screen |
| `q` / `Ctrl-C` | Quit |

Discs fall into place, taking longer the further they drop. The CPU searches in a background thread, so the screen keeps animating while it thinks, and it briefly highlights its chosen column before dropping. When someone wins, the four connected discs flash; winning showers the screen with confetti and losing makes it rain. The side panel keeps a win / loss / draw tally for the session.

## The evaluation panel

Press `e` to show a value above every column, from the point of view of the player to move:

- **Win n** / **Loss n** — a result the search has *proved*; the game ends after `n` moves counting this one.
- **+88**, **−152**, … — a heuristic score when the search could not reach the end in time. Higher is better for the player to move.
- **…** while the search is still running, **?** if it ran out of time without a value.

On small boards (around 5 × 4 and below) the search reaches the end of the game, so every column shows a proven result. See [strategy](strategy.md).

## Language

The interface is in English by default. Switch to Japanese with `l` on the title screen, or start the game with `--lang ja` (this also works for `replay`).

## Terminal requirements

The required size depends on the board:

| Board | Terminal |
|---|---|
| 4×4, 5×4 | 64 × 20 |
| 6×5 | 66 × 22 |
| 7×6 | 72 × 24 |
| 8×7 | 78 × 26 |
| 9×7 | 84 × 26 |
| 10×9 | 90 × 30 |

A smaller terminal shows a message asking you to enlarge it. A true-colour (24-bit) terminal is recommended. If box-drawing characters look misaligned in a CJK locale, set your terminal's *East Asian Ambiguous width* to 1 (narrow).
