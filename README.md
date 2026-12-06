# BLOCKFALL

テトリスガイドライン準拠のルール（SRS・7-bag・ホールド・ロック遅延・T-Spin 判定・得点体系）で動く、Rust 製の落ち物パズルゲームです（Windows 11 向け）。
商標「TETRIS」の名称・ロゴ・楽曲は使用していません。

## 主な機能

- マラソン（150 ライン）と 1〜8 人対戦（人間 2 人まで + AI、AI 同士の観戦）
- 調整可能な AI（ビーム探索: 先読みの深さ・幅 0〜20、評価関数の重み、速度、ミス率。別スレッドで思考）
- おじゃまライン（割合・送り遅延・連続消し倍率を設定可能）
- フィールド幅・高さ、ブロックの大きさ、NEXT 数（0〜6）、HOLD 数（0〜5）
- 演出（パーティクル・フラッシュ・揺れ・軌跡）、背景 10 種、配色テーマ 7 種
- プログラムで合成する効果音・BGM（柔らかい音色 50 種から選択）
- 日本語 / English 表示、Windows 標準フォント使用

## ビルドと実行

Rust（`stable-x86_64-pc-windows-gnu` で確認）が必要です。

```powershell
cargo run --release
```

AI 同士の対戦をすぐに観る:

```powershell
cargo run --release -- --watch
```

テスト:

```powershell
cargo test --release
```

GNU ツールチェーン同梱の MinGW には `libimm32.a` が無いため、`lib/gnu/libimm32.a`（winapi-x86_64-pc-windows-gnu クレート由来、MIT/Apache-2.0）を同梱し `build.rs` でリンクしています。

## 操作（1 人用 / 対 AI）

| 操作 | キー |
|---|---|
| 左右移動 | ← → |
| ソフトドロップ / ハードドロップ | ↓ / Space |
| 右回転 / 左回転 | ↑・X / Z・Ctrl |
| ホールド | Shift・C |
| ポーズ（ポーズ中に S で設定） | Esc |

2 人のときは 1P = WASD + Q/E + Tab、2P = 矢印 + , . + /。

## ドキュメント

- [設計仕様書](docs/design_spec.md)
- [設計進捗表](docs/progress.md)
