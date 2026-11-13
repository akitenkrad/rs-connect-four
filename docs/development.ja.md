[English](development.md) | **日本語**

# 開発者向け情報

## ビルド

```sh
cargo build --release
cargo run --release                      # play
cargo run --release -- replay FILE       # replay a record
```

rs-connect-four は Rust edition 2024 で，描画に [ratatui](https://ratatui.rs)，コマンドラインに [clap](https://docs.rs/clap) を使っています．構成は [rs-nim](https://github.com/akitenkrad/rs-nim) と [rs-tic-tac-toe](https://github.com/akitenkrad/rs-tic-tac-toe) にならっています．

## ソース構成

| ファイル | 役割 |
|---|---|
| `src/main.rs` | コマンドラインの解析，イベントループ（33 ms ごとの tick），`replay --print` |
| `src/lib.rs` | 以下のモジュールをライブラリとして公開する（結合テストのため） |
| `src/game.rs` | 4 × 4〜10 × 9 の任意サイズのビットボード，ルール，列の呼び方，勝ち判定．UI に依存しない |
| `src/search.rs` | αβ 枝刈り付きの negamax，置換表，反復深化，ヒューリスティック評価 |
| `src/ai.rs` | 難易度，別スレッドでの CPU の着手選択，小さな xorshift 乱数 |
| `src/record.rs` | `.c4rec` 棋譜の読み書きと，任意の手数の局面の再構成 |
| `src/i18n.rs` | 画面に出るすべての文言の英語と日本語 |
| `src/app.rs` | 画面遷移，入力，通常モードとリプレイモード，バックグラウンド分析，落下アニメーション，セッション戦績，紙吹雪と雨 |
| `src/ui.rs` | 描画と，盤に応じた必要端末サイズの計算 |

CPU・ヒント・評価パネルの探索は別スレッドで動きます．要求には対局 ID を付けているので，新しい対局を始めたりタイトルに戻ったりした後に届いた古い結果は捨てられます．

## テスト

```sh
cargo test                              # unit and integration tests
cargo test -- --ignored --nocapture     # text dump of the screens and a full game against the CPU
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

結合テストは `tests/` にあります．

| ファイル | 確かめること |
|---|---|
| `game.rs` | 全方向の 4 つ並び，最小・最大の盤の端での勝ち，引き分け，不正な手，ランダム対局でのビットボードの勝ち判定と素朴な実装の照合 |
| `search.rs` | 4 × 4・5 × 4・4 × 5 での完全探索とメモ化なしミニマックスの照合，7 × 6 での戦術，証明していない勝ち負けを返さないこと |
| `ai.rs` | どの難易度も合法手だけを指す，つよいが制限時間内に答える |
| `record.rs`，`record_i18n.rs` | パース，行番号付きの各エラー，往復，全サンプル棋譜，言語ごとの既定名 |
| `app.rs`，`app_i18n.rs`，`ui.rs`，`i18n.rs` | リプレイの移動，保存，バックグラウンド思考，4 × 4・7 × 6・10 × 9 の最小サイズでの全画面の描画（両言語） |
| `cli.rs` | `replay --print` の出力とエラー |
