[English](replay.md) | **日本語**

# 棋譜とリプレイ

rs-connect-four はテキスト形式の棋譜ファイル（`.c4rec`）から対局を再生できます．棋譜は手で書いても，別のプログラムで生成しても，自分の対局から保存してもかまいません．リプレイは録画にも使えるように作ってあり，一定の間隔で自動再生し，最後まで再生したら自動で終了できます．

## 棋譜の再生

```sh
rs-connect-four replay examples/records/standard-red-wins.c4rec
```

盤のサイズは棋譜に書かれたものを使います．

| オプション | 説明 |
|---|---|
| `<FILE>` | 棋譜ファイル．`-` で標準入力から読む |
| `--interval <INTERVAL>` | 自動再生の 1 手あたりの間隔（ミリ秒．既定 `1500`．石が落ちるアニメーションより短い値は，その長さに切り上げ） |
| `--paused` | 一時停止の状態で開始 |
| `--exit-on-end` | 終局した棋譜の最後まで再生したら，3 秒後に終了 |
| `--print` | TUI を起動せず，再生内容をテキストで出力 |
| `--lang <LANG>` | 表示言語．`en`（既定）か `ja`．`--print` の出力にも効く |

ファイルが読めない場合や棋譜に誤りがある場合は，TUI を起動する前に問題点（行番号付き）を標準エラーに出し，終了コード 1 で終わります．

### リプレイ中の操作

| キー | 動作 |
|---|---|
| `Space` | 再生 / 一時停止 |
| `→` / `l` | 1 手進む（アニメーション付き） |
| `←` / `h` | 1 手戻る |
| `Home` / `g` | 先頭へ |
| `End` / `G` | 末尾へ |
| `+` / `-` | 速く / 遅く（1 段 250 ms） |
| `e` | 評価パネルの表示切替 |
| `q` / `Esc` / `Ctrl-C` | 終了 |

ステータス欄には再生中かどうか，手数（`k/N`），現在の間隔を表示します．最後の手で終局していれば，結果パネルに勝者の名前か引き分けを表示します．途中で終わる棋譜では「棋譜の終わり」と表示します．

### テキスト出力

`--print` は棋譜を検査し，各手と，その手の後の盤面（`R` = 赤，`Y` = 黄）を出力します．

```sh
rs-connect-four --lang ja replay examples/records/standard-red-wins.c4rec --print
```

```text
...
手数 15: Alice 赤 b
. . . . . . .
. . . . . . .
. . . Y . . .
. R R R R . .
. Y Y R R Y .
. Y R R Y Y .
勝者: Alice
```

## 自分の対局を保存する

対局中または結果画面で `s` を押すと，現在の対局を `c4-<unix 秒>.c4rec` として保存します．保存先はカレントディレクトリです．`--record-dir <DIR>` を付けて起動すると変えられます．

```sh
rs-connect-four --record-dir ~/c4-records
```

保存した棋譜には既定の名前を書きません．そのため英語では You / CPU，日本語では あなた / CPU と表示されます．名前を付けるには `human` / `cpu` の行を追加します．

## `.c4rec` 形式

棋譜は UTF-8 のテキストで，`key = value` 形式のヘッダの後に，1 行 1 手で着手を並べます．

```text
# rs-connect-four record v1
cols  = 7          # 4..10           (default: 7)
rows  = 6          # 4..9            (default: 6)
first = human      # human | cpu     (default: human; the first player plays Red)
human = Alice      # optional display name of the "human" side (default: You / あなた)
cpu   = Bob        # optional display name of the "cpu" side   (default: CPU)

d                  # move: a column letter a.. (case-insensitive) ...
4                  # ... or a column number from 1
```

規則:

- `#` 以降はコメント，空行は無視します．
- ヘッダのキーは最初の着手より前にだけ書けます．未知のキー・重複したキー，範囲外のサイズはエラーです．
- 着手は `first` から交互で，`first` が赤を持ちます．
- `human` と `cpu` は 2 つの陣営を表すだけです．リプレイでは指定した名前で表示するので，任意の 2 人の対局を記録できます．
- 存在しない列・満杯の列への着手と，終局後の着手はエラーです．終局前で終わる棋譜は許されます．

[`examples/records/`](../examples/records/) のサンプル棋譜:

| ファイル | 内容 |
|---|---|
| `standard-red-wins.c4rec` | 7 × 6．赤が両取りで勝つ |
| `small-board.c4rec` | 5 × 4 の盤での対局 |
| `unfinished.c4rec` | 途中で終わる棋譜 |

## 録画する

リプレイを使えば同じ対局を何度でも再現できるので，録画のやり直しも簡単です．録画する端末は盤に足りる大きさにしてください（[端末の要件](gameplay.ja.md#端末の要件) を参照）．

[asciinema](https://asciinema.org) の場合:

```sh
asciinema rec -c "rs-connect-four replay game.c4rec --exit-on-end" c4.cast
```

[VHS](https://github.com/charmbracelet/vhs) の場合は，次のようなテープファイルを使います．

```text
Output c4.gif
Set Width 1200
Set Height 700
Type "rs-connect-four replay game.c4rec --interval 1200 --exit-on-end --graphics off"
Enter
Sleep 30s
```

`--exit-on-end` は最終盤面と結果を 3 秒間表示してから終了するので，録画がきれいに終わります．VHS では必ず `--graphics off` を付けてください．VHS は画像の問い合わせに Sixel 端末として応答しますが，その録画には画像が映りません．録画しながら手動で 1 手ずつ進めたい場合は，代わりに `--paused` を使ってください．
