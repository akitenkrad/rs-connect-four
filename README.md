<p align="center"><img src="docs/assets/hero.svg" width="100%"></p>

**English** | [日本語](README.ja.md)

# rs-connect-four

Connect Four in your terminal, on any board from 4 × 4 to 10 × 9. Play against a CPU that searches with alpha-beta on bitboards, see every column evaluated, and replay recorded games from `.c4rec` files — handy for recording videos. The interface is in English or Japanese. Built with [ratatui](https://ratatui.rs).

## Install

```sh
cargo install --git https://github.com/akitenkrad/rs-connect-four
```

Or from a clone:

```sh
cargo run --release
```

The standard 7 × 6 board needs a 72 × 24 terminal (90 × 30 for the largest board); true colour (24-bit) is recommended.

## Quick start

```sh
rs-connect-four                                                   # play on 7 x 6
rs-connect-four --cols 9 --rows 7                                 # a wider board
rs-connect-four replay examples/records/standard-red-wins.c4rec   # replay a game record
rs-connect-four graphics                                          # check terminal image support
```

Press `a` on the title screen to open the About screen (rules, how to read the column evaluations, difficulty levels, controls and version). `--graphics auto|kitty|sixel|iterm2|off` chooses the terminal image protocol (default `auto`); see [gameplay](docs/gameplay.md#terminal-images).

## Documentation

- [Playing rs-connect-four](docs/gameplay.md) — rules, board size, settings and controls
- [Strategy and search](docs/strategy.md) — what is known, double threats, and how the CPU searches
- [Game records and replay](docs/replay.md) — the `.c4rec` format, replay options and recording videos
- [Development](docs/development.md) — source layout and tests

Part of [rs-games](https://github.com/akitenkrad/rs-games), a collection of terminal games written in Rust.

## License

[MIT](LICENSE)
