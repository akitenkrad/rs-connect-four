**English** | [日本語](development.ja.md)

# Development

## Building

```sh
cargo build --release
cargo run --release                      # play
cargo run --release -- replay FILE       # replay a record
```

rs-connect-four uses Rust edition 2024, [ratatui](https://ratatui.rs) for drawing and [clap](https://docs.rs/clap) for the command line. Its structure follows [rs-nim](https://github.com/akitenkrad/rs-nim) and [rs-tic-tac-toe](https://github.com/akitenkrad/rs-tic-tac-toe).

## Source layout

| File | Role |
|---|---|
| `src/main.rs` | Command-line parsing, the event loop (33 ms tick) and `replay --print` |
| `src/lib.rs` | Exposes the modules below as a library for the integration tests |
| `src/game.rs` | Bitboard board of any size from 4 × 4 to 10 × 9, rules, column names and win detection. Independent of the UI |
| `src/search.rs` | Negamax with alpha-beta pruning, transposition table, iterative deepening and heuristic evaluation |
| `src/ai.rs` | Difficulty levels, CPU move selection on a background thread, and a small xorshift RNG |
| `src/record.rs` | Reading and writing `.c4rec` records, and rebuilding the position after any number of moves |
| `src/i18n.rs` | English and Japanese text for everything the user sees |
| `src/app.rs` | Screens, input, normal and replay modes, background analysis, drop animation, session tally, confetti and rain |
| `src/ui.rs` | Drawing, and the terminal size needed for a given board |

The CPU, the hint and the evaluation panel run their searches on a background thread. Each request carries the current game's ID, so a result that arrives after you start a new game or go back to the title is discarded.

## Tests

```sh
cargo test                              # unit and integration tests
cargo test -- --ignored --nocapture     # text dump of the screens and a full game against the CPU
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The integration tests live in `tests/`:

| File | What it checks |
|---|---|
| `game.rs` | Fours in every direction, at the edges of the smallest and largest boards, draws, illegal moves, and the bitboard win check against a plain implementation over random games |
| `search.rs` | Full search on 4 × 4, 5 × 4 and 4 × 5 against an unmemoised minimax; tactics on 7 × 6; never reporting an unproved win or loss |
| `ai.rs` | Every difficulty plays only legal moves, and Strong answers within its time limit |
| `record.rs`, `record_i18n.rs` | Parsing, every error kind with its line number, the round trip and every sample record; default names per language |
| `app.rs`, `app_i18n.rs`, `ui.rs`, `i18n.rs` | Replay navigation, saving, background thinking, and rendering every screen in both languages on 4 × 4, 7 × 6 and 10 × 9 at the minimum size |
| `cli.rs` | `replay --print` output and errors |
