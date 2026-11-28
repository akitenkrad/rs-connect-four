<p align="center"><img src="docs/assets/hero.svg" width="100%"></p>

[English](README.md) | **日本語**

# rs-connect-four

ターミナルで遊ぶ四目並べです．盤は 4 × 4 から 10 × 9 まで選べます．ビットボード上の αβ 探索で読む CPU と対戦でき，各列の評価を表示できます．`.c4rec` 形式の棋譜ファイルから対局を再生でき，録画にも使えます．表示は英語と日本語を切り替えられます．描画には [ratatui](https://ratatui.rs) を使っています．

## インストール

```sh
cargo install --git https://github.com/akitenkrad/rs-connect-four
```

クローンして実行する場合:

```sh
cargo run --release
```

標準の 7 × 6 の盤には 72 × 24 の端末が必要です（最大の盤では 90 × 30）．True Color（24bit）対応の端末を推奨します．

## クイックスタート

```sh
rs-connect-four                                                   # play on 7 x 6
rs-connect-four --cols 9 --rows 7                                 # a wider board
rs-connect-four replay examples/records/standard-red-wins.c4rec   # replay a game record
rs-connect-four graphics                                          # check terminal image support
```

タイトル画面で `a` を押すと About 画面（ルール，列ごとの評価の読み方，難しさの違い，操作，バージョン）が開きます．`--graphics auto|kitty|sixel|iterm2|off` で端末の画像方式を選べます（既定は `auto`）．[遊び方](docs/gameplay.ja.md#端末の画像) を参照してください．

## ドキュメント

- [遊び方](docs/gameplay.ja.md) — ルール，盤のサイズ，設定，操作
- [必勝法と探索](docs/strategy.ja.md) — 分かっていること，両取り，CPU の探索
- [棋譜とリプレイ](docs/replay.ja.md) — `.c4rec` 形式，リプレイのオプション，録画
- [開発者向け情報](docs/development.ja.md) — ソース構成とテスト

[rs-games](https://github.com/akitenkrad/rs-games)（Rust 製ターミナルゲームのコレクション）に収録しています．

## ライセンス

[MIT](LICENSE)
