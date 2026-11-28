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
| `a` | About screen | One-line summary, rules, how to read the column evaluations, difficulty levels, controls, version and repository URL. `Esc`, `a` or `q` goes back to the title (`q` does not quit here). The About screen fits in 80 × 24 cells, whatever the board size |
| `Enter` / `Space` | Start | |
| `q` | Quit | |

The version is shown in the bottom-right corner of the title screen, e.g. `v0.1.0 (abc1234)`: the package version and the short git commit hash of the build (just the version when the hash could not be read at build time).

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

## The result screen

When the game ends, the whole right-hand column becomes the result panel (the status, the session tally and the move log are hidden until you start again). From top to bottom:

- **Headline** — who won, or a draw, in the winner's colour; the frame flashes.
- **Final position** (only when the terminal shows images) — a small picture of the final board, with a red line through the winning four.
- **Card** — the number of moves and the board size, then (normal games only) the difficulty, the session tally and, if you asked for any, the number of hints.
- **Evaluation band** — one segment per move, coloured by how the game stood *after* that move, seen from you (in a replay, from the first player): your colour = ahead, grey = even, the opponent's colour = behind. A triangle above a segment, in the colour of the player who moved, marks a blunder. Without images the band is a row of coloured `■` (`▲` for a blunder); when it does not fit, the oldest moves are dropped and the row starts with `…`. The longest games (90 moves) fit as an image.
- **Legend** — `estimate: ■ ahead ■ even ■ behind ▲ blunder`, and the number of blunders for each side.
- **Keys** — `Enter` new game and `t` title (in a replay: `←` back one, `g` start, `t` title, `q` exit).

The band is an **estimate**, not a proven result. Each position after a move is searched with the CPU's own search at a **fixed depth of 4 moves** with no time limit, so the same game always gives the same band:

- A win or loss that the search proves within that depth is used as it is; a finished position uses the real result (a draw is even).
- Otherwise the heuristic score decides: ±100 or more is ahead / behind, anything in between is even.
- A move is a blunder when it lowers the mover's own evaluation by 100 or more, lets a proven win slip to even or worse, or walks into a proven loss. A move made in a position that was already a proven loss is never a blunder.

The depth is even on purpose: with an odd depth the side to move always gets the last move of the search, so the band would flip colour on every move. The estimate runs on a background thread (up to about 0.15 s on the largest board); the band shows “Analyzing…” until it is ready.

## The evaluation panel

Press `e` to show a value above every column, from the point of view of the player to move:

- **Win n** / **Loss n** — a result the search has *proved*; the game ends after `n` moves counting this one.
- **+88**, **−152**, … — a heuristic score when the search could not reach the end in time. Higher is better for the player to move.
- **…** while the search is still running, **?** if it ran out of time without a value.

On small boards (around 5 × 4 and below) the search reaches the end of the game, so every column shows a proven result. See [strategy](strategy.md).

## Language

The interface is in English by default. Switch to Japanese with `l` on the title screen, or start the game with `--lang ja` (this also works for `replay`).

## Terminal images

`--graphics` chooses the terminal image protocol. It also works with `replay` and `graphics`.

| Value | Meaning |
|---|---|
| `auto` (default) | Ask the terminal at start-up and use kitty, iTerm2 or Sixel, in that order, when it supports one. No images inside tmux or GNU screen, when standard input or output is not a terminal, or when the terminal does not answer within two seconds |
| `kitty`, `sixel`, `iterm2` | Use that protocol whatever the terminal answers, also inside tmux or GNU screen. The terminal is still asked for the size of one cell in pixels; no images when standard input or output is not a terminal or when that size is unknown |
| `off` | Never use images |

When images can be used, the board and the title logo are drawn as images:

- **Result screen**: the final position and the evaluation band are images (see [the result screen](#the-result-screen)); everything else in the result panel stays text.
- **Board**: the preview row and the grid become one image of a board with round holes. Discs are round with a highlight on top and a shade below. The selected column has a blue edge and hinted columns a green one. A win is shown by a red line through the centres of the four discs and red rims around their holes; the image does not flash. The falling disc is drawn in the image as it drops. The row of column evaluations above the board and the column names below it stay text. Game over and replays use the same image.
- **Title logo**: “CONNECT FOUR” in a built-in stroke font with a soft glow, between a red and a yellow disc, in the same three rows as the text logo. The logo does not move. When the terminal is too narrow for it, the text logo is used.

With `--graphics off`, or when images cannot be used, everything is drawn with text as before. `rs-connect-four graphics` prints the chosen protocol, the size of one cell in pixels and the reason for the choice, plus `TERM`, `TERM_PROGRAM`, tmux, screen and SSH, and shows a test image when images can be used (press any key to return). `replay --print` never asks the terminal. With kitty, images are deleted when the game exits, also on `Ctrl-C` or a crash.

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
