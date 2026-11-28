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
| `src/analysis.rs` | 結果画面の推定の帯．各手の後の局面を深さ固定（`ESTIMATE_DEPTH` = 4）・時間制限なしで探索し，片方の側から見た値に直す．優勢・互角・劣勢の閾値と悪手の判定．UI に依存しない |
| `src/record.rs` | `.c4rec` 棋譜の読み書きと，任意の手数の局面の再構成 |
| `src/i18n.rs` | 画面に出るすべての文言の英語と日本語 |
| `src/app.rs` | 画面遷移（タイトル・About・対局），入力，通常モードとリプレイモード（リプレイから `t` でタイトルへ），バックグラウンド分析，終局ごとに 1 回だけ別スレッドで求める結果の帯，ヒントの回数，落下アニメーション，セッション戦績，紙吹雪と雨 |
| `src/ui/mod.rs` | 描画（About 画面とタイトル画面のバージョンを含む）と，盤に応じた必要端末サイズの計算．端末が画像を出せるときは下の画像を使い，出せないときは文字で描く |
| `src/ui/board_image.rs` | 盤（予告の行と格子）を 1 枚の画像に描く．穴，光沢のある円盤，選択中とヒントの列，勝ちの線，予告の円盤，落ちる円盤．盤の状態・大きさ・列・勝ちのセル・予告・量子化した落下の位置・1 セルの画素数を鍵にキャッシュする |
| `src/ui/result_image.rs` | 結果画面の画像．最終局面の縮図（勝ちの線付き）と評価の推移の帯（悪手の印付き．区画が 2 px 未満になるときは新しい手だけに切り詰める）．中身・1 セルの画素数・セル数を鍵にキャッシュする |
| `src/ui/title_image.rs` | タイトルロゴ «CONNECT FOUR» を term-graphics の線画フォントで 1 枚の画像に描く．1 セルの画素数とセル数を鍵にキャッシュする |
| `src/build_info.rs` | タイトル画面と About 画面に出す版の文字列 `v0.1.0 (abc1234)` |
| `src/graphics.rs` | [term-graphics](https://github.com/akitenkrad/rs-term-graphics) の画像方式の判定を再エクスポートする．判定理由の文言は `i18n.rs` が持つ |

CPU・ヒント・評価パネル・結果の帯の探索は別スレッドで動きます．要求には対局 ID を付けているので，新しい対局を始めたり，リプレイで位置を動かしたり，タイトルに戻ったりした後に届いた古い結果は捨てられます．

### 結果の帯の深さと閾値の決め方

`examples/records/` の全棋譜の値を見て決めました（`cargo test -- --ignored --nocapture print_evaluation_table` で表示できます）．

- **深さ 4．** 奇数の深さでは探索の最後の手がいつも手番側になり，値がその側へ振れて帯の色が 1 手ごとに入れ替わります（深さ 5 では `standard-red-wins` の赤から見た値が −6，+87，−18，+81，…）．深さ 4 なら，赤が勝つ対局で赤はずっと優位のままです．深さ 6 は 10 × 9 で 1 局面最大 171 ms かかり，深さ 4 は最大 6.5 ms です（10 × 9 の 68〜83 手の対局全体で release 83〜134 ms）．帯は別スレッドで求めます．
- **優勢・劣勢は ±100．** 深さ 4 でも残る偶奇の揺れは最大 87 です（`standard-red-wins` の 1〜9 手目: 55，10，55，6，81，28，45，20，87．`small-board` と `unfinished` は ±55 以内）．最初のはっきりした優位は 208（10 手目）です．100 なら揺れは互角のまま，優位は拾えます．
- **悪手は下がり幅 100．** 3 つの棋譜では，ふつうの手は指した側の値を（同じ揺れで）**上げ** ます．下がったのは `standard-red-wins` の Bob の 10 手目 `f`（−87 → −208，121 下がる）だけで，この後に赤が勝ちにつながる脅威を作ります．Bob の 12 手目 `f` は読み切りの負けに踏み込む手です．100 はヒューリスティックの 3 つ並び 1 本分（120）より少し小さい値です．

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
| `app.rs`，`app_i18n.rs`，`ui.rs`，`i18n.rs` | リプレイの移動，リプレイから `t` でタイトルへ（既定に戻し，何も持ち越さない），保存，バックグラウンド思考と帯の推定（古い結果を捨てる），4 × 4・7 × 6・10 × 9 の最小サイズでの全画面の描画（両言語） |
| `cli.rs` | `replay --print` の出力とエラー |
| `about.rs` | About 画面の開閉，両言語で文言が 80 × 24 に収まること，タイトル画面の `a About` とバージョン |
| `graphics.rs` | 埋め込んだバージョン，画像方式の判定結果をアプリが持つこと，判定理由の文言，端末なしでの `graphics` |
| `ui_images.rs` | 画像を使うとき，盤とロゴの画像の領域に文字の円盤や紙吹雪を書かないこと，評価の行と列の名前の行は文字のままであること，終局とリプレイも画像で描くこと，鍵が変わったときだけ画像を作り直すこと |
| `ui_regression.rs` | タイトル・対局中・終局・リプレイの 90 × 26 の文字の画面が，画像対応の前に記録した `tests/all/ui_baseline/` と一致すること（タイトルは `a About` と版の行だけ違ってよい．終局とリプレイは結果の枠と `g/G`・`t` のキーに合わせて記録し直した） |
| `analysis.rs` | 帯が手ごとの深さ固定の `search::search` と両方の側から一致すること，終局した対局の最後が実際の勝敗であること，値の符号，悪手の判定，全サンプル棋譜の段階と悪手 |
| `result_images.rs` | 縮図（円盤の色・勝ちの線）と帯（区画の色・悪手の印）の画素，画像の大きさ＝セル数 × 1 セルの画素数，長い帯の切り詰め，キャッシュ，PNG の書き出し（`UI_IMAGE_PNG_DIR=… cargo test -- --ignored result_image_png_export`） |
| `result_screen.rs` | 右の列全体の結果の枠が両言語の 90 × 26 と最小サイズで文言を切らずに収まること，推定が届くまで «解析中…» を出すこと，文字の帯，盤の画像と結果の画像が重ならないこと |
