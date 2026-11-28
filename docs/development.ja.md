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
| `build.rs` | git の短いコミットハッシュを `RS_CONNECT_FOUR_GIT_HASH` として埋め込む（git が使えないときは `unknown`） |
| `src/main.rs` | コマンドラインの解析（`--graphics` を含む），イベントループ（33 ms ごとの tick），端末の準備と後始末，画像方式の判定，`graphics` サブコマンド，`replay --print` |
| `src/lib.rs` | 以下のモジュールをライブラリとして公開する（結合テストのため） |
| `src/game.rs` | 4 × 4〜10 × 9 の任意サイズのビットボード，ルール，列の呼び方，勝ち判定．UI に依存しない |
| `src/search.rs` | αβ 枝刈り付きの negamax，置換表，反復深化，ヒューリスティック評価 |
| `src/ai.rs` | 難易度，別スレッドでの CPU の着手選択，小さな xorshift 乱数 |
| `src/record.rs` | `.c4rec` 棋譜の読み書きと，任意の手数の局面の再構成 |
| `src/i18n.rs` | 画面に出るすべての文言の英語と日本語 |
| `src/app.rs` | 画面遷移（タイトル・About・対局），入力，通常モードとリプレイモード，バックグラウンド分析，落下アニメーション，セッション戦績，紙吹雪と雨 |
| `src/ui/mod.rs` | 描画（About 画面とタイトル画面のバージョンを含む）と，盤に応じた必要端末サイズの計算．端末が画像を出せるときは下の画像を使い，出せないときは文字で描く |
| `src/ui/board_image.rs` | 盤（予告の行と格子）を 1 枚の画像に描く．穴，光沢のある円盤，選択中とヒントの列，勝ちの線，予告の円盤，落ちる円盤．盤の状態・大きさ・列・勝ちのセル・予告・量子化した落下の位置・1 セルの画素数を鍵にキャッシュする |
| `src/ui/title_image.rs` | タイトルロゴ «CONNECT FOUR» を term-graphics の線画フォントで 1 枚の画像に描く．1 セルの画素数とセル数を鍵にキャッシュする |
| `src/build_info.rs` | タイトル画面と About 画面に出す版の文字列 `v0.1.0 (abc1234)` |
| `src/graphics.rs` | [term-graphics](https://github.com/akitenkrad/rs-term-graphics) の画像方式の判定を再エクスポートする．判定理由の文言は `i18n.rs` が持つ |

CPU・ヒント・評価パネルの探索は別スレッドで動きます．要求には対局 ID を付けているので，新しい対局を始めたりタイトルに戻ったりした後に届いた古い結果は捨てられます．

## テスト

```sh
cargo test                              # unit and integration tests
cargo test -- --ignored --nocapture     # text dump of the screens, a full game against the CPU, image timing and PNG export
UI_IMAGE_PNG_DIR=/tmp/c4 cargo test --lib -- --ignored --nocapture png   # write the board and logo images as PNG
cargo test --release -- --ignored --nocapture board_image                 # board image build time (under 2 ms)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

結合テストは 1 つのテスト実行ファイルにまとめています．入口は `tests/all.rs` で，`tests/all/` の各ファイルを `mod` で足します．新しいテストは `tests/` 直下ではなく `tests/all/` に置いてください．

| ファイル | 確かめること |
|---|---|
| `game.rs` | 全方向の 4 つ並び，最小・最大の盤の端での勝ち，引き分け，不正な手，ランダム対局でのビットボードの勝ち判定と素朴な実装の照合 |
| `search.rs` | 4 × 4・5 × 4・4 × 5 での完全探索とメモ化なしミニマックスの照合，7 × 6 での戦術，証明していない勝ち負けを返さないこと |
| `ai.rs` | どの難易度も合法手だけを指す，つよいが制限時間内に答える |
| `record.rs`，`record_i18n.rs` | パース，行番号付きの各エラー，往復，全サンプル棋譜，言語ごとの既定名 |
| `app.rs`，`app_i18n.rs`，`ui.rs`，`i18n.rs` | リプレイの移動，保存，バックグラウンド思考，4 × 4・7 × 6・10 × 9 の最小サイズでの全画面の描画（両言語） |
| `cli.rs` | `replay --print` の出力とエラー |
| `about.rs` | About 画面の開閉，両言語で文言が 80 × 24 に収まること，タイトル画面の `a About` とバージョン |
| `graphics.rs` | 埋め込んだバージョン，画像方式の判定結果をアプリが持つこと，判定理由の文言，端末なしでの `graphics` |
| `ui_images.rs` | 画像を使うとき，盤とロゴの画像の領域に文字の円盤や紙吹雪を書かないこと，評価の行と列の名前の行は文字のままであること，終局とリプレイも画像で描くこと，鍵が変わったときだけ画像を作り直すこと |
| `ui_regression.rs` | タイトル・対局中・終局・リプレイの 90 × 26 の文字の画面が，画像対応の前に記録した `tests/all/ui_baseline/` と一致すること（タイトルは `a About` と版の行だけ違ってよい） |
