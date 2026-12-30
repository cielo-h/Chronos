<p align="center">
  <img src="icon.svg" alt="Chronosのアイコン" width="128">
</p>

# Chronos

録画の確認と時間の計測に向いた、Windows向けの動画プレイヤーです。

<p align="center">
  <img src="docs/screenshot.png" alt="Chronosで動画を再生している画面" width="800">
</p>

## ダウンロード

[最新リリース](https://github.com/cielo-h/Chronos/releases/latest)から、次のどちらかを入手してください。

- **インストーラー版 (exe):** 実行して、画面の案内に従ってインストールします。
- **ポータブル版 (zip):** 好きな場所に展開して、`Chronos.exe`を実行します。

## 主な機能

- 録画中のMKVの再生とシーク
- 秒数指定のスキップ、コマ送り・コマ戻し
- 始点を設定して、現在位置との時間差を表示
- 名前を付けられるブックマーク（録画をまたいで一覧・絞り込み）
- 音声トラックの切り替え
- 現在のフレームの保存（PNG）とコピー
- シークバーのサムネイル表示

対応形式: mp4, mkv, ts, avi, mov, wmv, flv, webm, m4v, mpeg, mpg, m2ts, mxf

## 使い方

動画は「動画を開く」か、ウィンドウへのドラッグ&ドロップで開きます。映像領域の右クリックで、ブックマーク、音声トラック、動画を閉じる操作ができます。

下の段の操作は次のとおりです。

- **秒数ボタン / 1f:** 左クリックで戻り、右クリックで進みます。
- **ピンのボタン:** 左クリックで現在位置を始点に設定し、右クリックで始点を0秒に戻します。

### ショートカットキー

| キー | 操作 |
|---|---|
| Space | 再生/一時停止 |
| ← / → | 5秒戻る/進む |
| Home / End | 先頭/末尾に移動 |
| , / . | 1フレーム戻る/進む |
| Z | 始点に移動 |
| B | ブックマークを追加 |
| M | ミュート |
| Alt + 1〜4 | 表示倍率を25% / 50% / 100% / 200%にする |

キーは設定画面で変更できます。

## データの保存先

設定、ブックマーク、ログは`%APPDATA%\Chronos`に保存されます。ポータブル版も同じ場所を使います。

## ビルド

Windows (x64, MSVC) 向けです。

必要なもの:

- Rust（2024エディションに対応した版）
- Visual Studio Build Tools（C++）
- LLVM（`C:\Program Files\LLVM`）

次のファイルはリポジトリに含まれないので、`lib/`に配置してください。

```
lib/
├─ ffmpeg/   FFmpegの共有ライブラリ版（bin, include, lib）
├─ mpv/      libmpv-2.dll とインポートライブラリ
├─ fonts/    NotoSansJP-Regular.ttf
└─ cursor/   cursor32.png, cursor48.png, cursor64.png, cursor96.png, cursor128.png
```

```sh
cargo build --release
```

## ライセンス

Chronosのソースコードは[MIT License](LICENSE)で公開しています。

配布版には、次のサードパーティ製ソフトウェアが含まれます。

- [mpv (libmpv)](https://mpv.io/): LGPL
- [FFmpeg](https://ffmpeg.org/): LGPL
- [Noto Sans JP](https://fonts.google.com/noto/specimen/Noto+Sans+JP): SIL Open Font License 1.1
- [Phosphor Icons](https://phosphoricons.com/): MIT
- Rustのクレート: [一覧](licenses/THIRD-PARTY-RUST.html)

ライセンス文とソースの入手先は[`licenses/`](licenses/)にあります。