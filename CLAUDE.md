# BLOCKFALL 開発メモ（Claude 向け）

## Git の運用
- 変更はコミットして作業ブランチに push したあと、続けて `main` にも反映（マージ）して push する。
- `main` に作業ブランチに無いコミットがなければ fast-forward で進める（マージ用コミットは作らない）。ある場合はマージしてから push し、そのことを報告する。
- コミットメッセージは日本語で書く。

## 確認
- 変更後は `cargo test --release` と `cargo clippy --release --all-targets` を通す。
- Linux でのビルドには `libasound2-dev`、日本語表示には日本語フォント（例: `fonts-noto-cjk`）が必要。
- 仕様は `docs/design_spec.md`、経緯は `docs/progress.md` に追記する。
