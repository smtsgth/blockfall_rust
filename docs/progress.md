# BLOCKFALL 設計進捗表

最終更新: 2026-12-02（v2.0）

凡例: ✅ 完了 / 🔄 作業中 / ⬜ 未着手 / ⏸ 対象外（将来） / 👀 要目視確認

## 1. 工程サマリ

| 工程 | 状態 | 進捗 | 備考 |
|---|---|---|---|
| 環境構築（Rust GNU toolchain） | ✅ | 100% | rustc 1.100.1 / winget + rustup |
| 設計仕様書作成 | ✅ | 100% | `docs/design_spec.md` |
| 設計進捗表作成 | ✅ | 100% | 本書 |
| ロジック実装 | ✅ | 100% | `src/game/*` |
| 描画・入力実装 | ✅ | 100% | `src/render.rs`, `src/input.rs`, `src/main.rs` |
| 単体テスト | ✅ | 100% | v4.3: 82件 全件成功（計測用 1 件は ignore）（`cargo test --release`） |
| 静的解析 | ✅ | 100% | `cargo clippy --all-targets` 警告0 |
| 結合確認（ビルド・起動） | 🔄 | 70% | リリースビルド成功・起動とタイトル画面描画を確認。プレイ中画面の目視確認は未実施 |

## 2. 機能別進捗

| ID | 機能 | 仕様書章 | 実装ファイル | 設計 | 実装 | テスト | 状態 |
|---|---|---|---|---|---|---|---|
| F01 | 盤面 10×40 / 衝突判定 | 4 | game/board.rs | ✅ | ✅ | ✅ | ✅ |
| F02 | ミノ形状・色・4回転状態 | 5.1–5.2 | game/piece.rs | ✅ | ✅ | ✅ | ✅ |
| F03 | 出現位置・出現直後1行落下 | 5.3 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| F04 | 7-bag ランダマイザ / Next 5個 | 6 | game/bag.rs | ✅ | ✅ | ✅ | ✅ |
| F05 | SRS 回転・ウォールキック | 7 | game/srs.rs | ✅ | ✅ | ✅ | ✅ |
| F06 | 重力（レベル別速度式） | 8.1 | game/scoring.rs | ✅ | ✅ | ✅ | ✅ |
| F07 | ソフトドロップ（20倍・1点/行） | 8.2 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| F08 | ハードドロップ（即ロック・2点/行） | 8.3 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| F09 | ゴーストピース | 8.4 | game/mod.rs, render.rs | ✅ | ✅ | ✅ | 👀 |
| F10 | ロック遅延 0.5s / 15回リセット | 8.5 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| F11 | ホールド（1ミノ1回） | 9 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| F12 | ライン消去 | 10.1 | game/board.rs | ✅ | ✅ | ✅ | ✅ |
| F13 | T-Spin / Mini 判定 | 10.2 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| F14 | 得点・B2B・コンボ・全消し | 11.1–11.4 | game/scoring.rs | ✅ | ✅ | ✅ | ✅ |
| F15 | レベル・マラソン150ライン | 11.5 | game/scoring.rs | ✅ | ✅ | ✅ | ✅ |
| F16 | ゲームオーバー（Block/Lock Out） | 12 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| F17 | キー入力・DAS/ARR | 13 | input.rs | ✅ | ✅ | ✅ | ✅ |
| F18 | 画面描画・画面状態遷移 | 14 | render.rs, main.rs | ✅ | ✅ | − | 👀 |
| F19 | サウンド | 1.1 | − | ⏸ | ⏸ | ⏸ | ⏸ |
| F20 | IRS/IHS・180度回転 | 1.1 | − | ⏸ | ⏸ | ⏸ | ⏸ |

## 3. テスト進捗

| ID | 内容 | テスト関数 | 結果 |
|---|---|---|---|
| T01 | 7-bag の網羅性 | `bag::every_seven_contains_all_kinds`, `preview_has_five` | ✅ |
| T02 | ミノ回転形状 | `piece::t_rotation_states_match_srs`, `i_rotation_states_match_srs`, `spawn_columns_follow_guideline` | ✅ |
| T03 | 壁際 I 回転キック | `game::i_kicks_off_left_wall` | ✅ |
| T04 | T-Spin Triple キック5 | `game::tspin_triple_uses_fifth_kick` | ✅ |
| T05 | ライン消去 | `board::clear_lines_shifts_rows_down`, `walls_are_occupied` | ✅ |
| T06 | 出現位置・1行落下 | `game::spawn_drops_one_row_immediately` | ✅ |
| T07 | ハード/ソフトドロップ | `game::hard_drop_scores_two_per_row_and_locks`, `soft_drop_scores_one_per_row` | ✅ |
| T08 | ロック遅延・リセット上限 | `game::lock_delay_half_second`, `lock_resets_limited_to_15` | ✅ |
| T09 | ホールド制限 | `game::hold_only_once_per_piece` | ✅ |
| T10 | 得点（Tetris/B2B/コンボ/全消し） | `scoring::tetris_b2b_and_combo`, `tspin_without_lines_keeps_b2b`, `perfect_clear_bonus` | ✅ |
| T11 | T-Spin / Mini 判定 | `game::tspin_double_detected`, `tspin_mini_detected` | ✅ |
| T12 | Block Out | `game::block_out_ends_game` | ✅ |
| T13 | DAS/ARR | `input::das_then_arr`, `last_pressed_direction_wins`, `release_stops` | ✅ |
| T14 | 重力式・レベルアップ | `scoring::gravity_and_level_up` | ✅ |

| T15 | 攻撃量表 | `garbage::attack_table` | ✅ |
| T16 | 相殺・受け取り | `game::garbage_received_on_non_clearing_lock`, `attack_cancels_pending_first`, `board::garbage_pushes_up_with_hole` | ✅ |
| T17 | ガベージでトップアウト | `board::garbage_overflow_detected` | ✅ |
| T18 | AI 配置の到達可能性 | `ai::enumerated_placements_are_reachable`, `enumerate_covers_all_columns` | ✅ |
| T19 | AI の配置選択 | `ai::prefers_flat_and_clears_tetra`, `avoids_holes` | ✅ |
| T20 | AI 耐久（300 ミノ・100 ライン以上） / AI 対戦で決着・攻撃 | `ai::controller_survives_many_pieces`, `session::ai_vs_ai_reaches_a_result_and_sends_garbage`, `countdown_then_play` | ✅ |
| T21 | 設定の保存・読込 | `settings::round_trip`, `preset_cycle_and_garbage_input` | ✅ |
| T22 | 合成 WAV | `synth::wav_header_is_valid`, `all_sfx_render_nonsilent`, `melody_fits_chords`, `bgm_length`, `note_parsing` | ✅ |

| T23 | 盤面サイズ変更 | `board::custom_sizes`, `piece::spawn_centered_on_custom_width`, `game::custom_field_spawn_and_lock_out` | ✅ |
| T24 | 可変盤面での AI | `ai::works_on_custom_field_sizes` | ✅ |
| T25 | NEXT 表示数 | `bag::preview_has_max`, `settings::slots_and_block_size_rules` | ✅ |
| T26 | 3 人以上の対戦 | `session::eight_player_battle_ranks_everyone`, `solo_versus_ends_on_top_out` | ✅ |
| T27 | カウントダウンなし | `session::no_countdown_starts_immediately` | ✅ |
| T28 | レイアウト計算 | `render::layouts_fit_for_one_to_eight_players`, `block_size_setting_caps_cells_and_larger_counts_shrink` | ✅ |
| T29 | 設定・対戦構成の保存 | `settings::round_trip`, `slots_and_block_size_rules`, `fx::effect_levels_are_respected` | ✅ |

| T30 | おじゃま割合 | `session::garbage_ratio_scales_and_carries` | ✅ |
| T31 | 送り遅延・相殺順 | `game::garbage_delay_holds_lines_until_ready`, `cancellation_is_oldest_first` | ✅ |
| T32 | 音色 50 種 | `voices::fifty_named_voices`, `no_voice_is_square_or_triangle_like`, `voices_are_soft`, `synth::all_voices_render_soft_nonsilent_effects`, `instrument_notes_sustain_then_release`, `bgm_length_and_finite` | ✅ |
| T33 | 新設定の保存 | `settings::round_trip` | ✅ |
| T34 | 言語切替 | `lang::switching_language_changes_text` | ✅ |
| T35 | HOLD 数 | `game::hold_slots_zero_to_five`, `ai::ai_survives_with_several_hold_slots` | ✅ |
| T36 | メニューのキーリピート | `input::menu_key_repeats_while_held` | ✅ |

| T37 | 連続消し倍率 | `garbage::combo_ratio_scales_only_combo_bonus` | ✅ |
| T38 | x1〜x4 表記 | `scoring::labels_use_multiplier_notation` | ✅ |
| T39 | 連続消し行数・5 秒保持 | `game::combo_panel_counts_lines_and_lingers_five_seconds` | ✅ |
| T40 | ポーズ中の設定反映 | `session::live_settings_reach_running_players` | ✅ |

| T41 | 深さ・幅 0 は先読みなし | `ai::zero_depth_or_width_means_no_lookahead` | ✅ |
| T42 | NEXT を超える先読みも実際の順番 | `ai::upcoming_follows_the_real_bag_beyond_next` | ✅ |
| T43 | 深さ・幅を変えても生存・到達可能 | `ai::deep_wide_search_survives_and_stays_reachable`, `settings::lookahead_settings_range_and_legacy_key` | ✅ |

| T44 | 非同期探索で update がブロックしない | `ai::async_search_does_not_block_and_then_plays` | ✅ |
| T45 | ミノが変わったら古い結果を捨てる | `ai::stale_search_is_discarded_when_piece_changes` | ✅ |
| T46 | スナップショット探索 = 直接探索 | `ai::snapshot_search_matches_direct_search` | ✅ |

## 4. v2.0 進捗（対戦・AI・演出・サウンド・配色）

| ID | 機能 | 仕様書章 | 実装ファイル | 設計 | 実装 | テスト | 状態 |
|---|---|---|---|---|---|---|---|
| V01 | ゲームモード（MARATHON / VS AI / VS 2P / AI vs AI） | 16 | session.rs, main.rs | ✅ | ✅ | ✅ | ✅ |
| V02 | 2P キー割り当て | 16.1 | input.rs | ✅ | ✅ | − | 👀 |
| V03 | カウントダウン・勝敗・再戦 | 16 | session.rs | ✅ | ✅ | − | 👀 |
| V04 | 攻撃量表 | 17.1 | game/garbage.rs | ✅ | ✅ | ✅ | ✅ |
| V05 | 相殺・おじゃま挿入・メーター | 17.2 | game/mod.rs, board.rs | ✅ | ✅ | ✅ | ✅ |
| V06 | GameEvent 発行 | 24 | game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| V07 | AI 配置列挙（到達保証） | 18.1 | ai.rs | ✅ | ✅ | ✅ | ✅ |
| V08 | AI 評価関数・先読み・ミス率 | 18.2 | ai.rs | ✅ | ✅ | ✅ | ✅ |
| V09 | AI 操作コントローラ | 18.3 | ai.rs | ✅ | ✅ | ✅ | ✅ |
| V10 | AI 調整パラメータ・プリセット（AI A / AI B の2系統） | 18.4–18.5 | settings.rs, menu.rs | ✅ | ✅ | ✅ | ✅ |
| V11 | パーティクル・フラッシュ・シェイク・軌跡 | 19 | fx.rs, render.rs | ✅ | ✅ | − | 👀 |
| V12 | 背景装飾・ポップ表示 | 19 | render.rs | ✅ | ✅ | − | 👀 |
| V13 | 波形合成・WAV 生成 | 20 | synth.rs | ✅ | ✅ | ✅ | ✅ |
| V14 | 効果音 | 20 | synth.rs, audio.rs | ✅ | ✅ | − | 👀 |
| V15 | BGM（メニュー / ゲーム） | 20 | synth.rs, audio.rs | ✅ | ✅ | − | 👀 |
| V16 | 配色テーマ 7 種 | 21 | theme.rs | ✅ | ✅ | − | ✅（設定画面で NEON 表示を確認） |
| V17 | 設定画面・保存 | 22 | menu.rs, settings.rs | ✅ | ✅ | ✅ | ✅ |

## 4.1 v2.1 進捗（明るい配色・Windows フォント・音源変更）

| ID | 機能 | 仕様書章 | 実装ファイル | 設計 | 実装 | テスト | 状態 |
|---|---|---|---|---|---|---|---|
| W01 | 全テーマを明るい配色に変更（7種） | 21 | theme.rs, render.rs, menu.rs | ✅ | ✅ | ✅（明るさ・文字コントラスト検証） | 👀 |
| W02 | Windows フォント読込・既定フォント化 | 25 | font.rs, main.rs | ✅ | ✅ | ✅（フォント存在・解析・日本語グリフ） | 👀 |
| W03 | UI 日本語化 | 25 | menu.rs, render.rs, settings.rs, session.rs | ✅ | ✅ | − | 👀 |
| W04 | 矩形波・三角波の廃止、FM / Organ / Pluck / Sine / Noise 音源 | 20 | synth.rs | ✅ | ✅ | ✅（急峻な段差なし・撥弦の減衰） | ✅ |
| W05 | 効果音・BGM の再設計 | 20 | synth.rs | ✅ | ✅ | ✅ | 👀（試聴未実施） |

## 4.2 v3.0 進捗（各種設定・1〜8 人対戦）

| ID | 機能 | 仕様書章 | 実装ファイル | 設計 | 実装 | テスト | 状態 |
|---|---|---|---|---|---|---|---|
| X01 | フィールド幅・高さ可変（盤面・出現・Lock Out） | 26 | game/board.rs, piece.rs, mod.rs | ✅ | ✅ | ✅ | ✅ |
| X02 | AI の可変盤面対応 | 26 | ai.rs | ✅ | ✅ | ✅ | ✅ |
| X03 | NEXT 表示数 0〜6 | 26 | bag.rs, render.rs | ✅ | ✅ | ✅ | 👀 |
| X04 | ブロックの大きさ（AUTO / px）・自動レイアウト・ウィンドウ可変 | 26, 28 | render.rs | ✅ | ✅ | ✅ | 👀 |
| X05 | カウントダウン有無 | 26 | session.rs | ✅ | ✅ | ✅ | ✅ |
| X06 | 落下演出・行消去演出の段階設定 | 27 | fx.rs, settings.rs | ✅ | ✅ | ✅ | 👀 |
| X07 | 1〜8 人対戦（攻撃先・順位・勝者） | 28 | session.rs | ✅ | ✅ | ✅ | ✅ |
| X08 | 対戦設定画面・構成の保存 | 28 | menu.rs, settings.rs | ✅ | ✅ | ✅ | 👀 |

## 4.3 v4.0 進捗（おじゃま設定・音色・背景・言語・淡いブロック）

| ID | 機能 | 仕様書章 | 実装ファイル | 設計 | 実装 | テスト | 状態 |
|---|---|---|---|---|---|---|---|
| Y01 | おじゃま割合 | 30 | session.rs | ✅ | ✅ | ✅ | ✅ |
| Y02 | おじゃま送り遅延・待機メーター | 30 | game/mod.rs, render.rs | ✅ | ✅ | ✅ | ✅ |
| Y03 | 柔らかい音色の加算合成エンジン | 31 | synth.rs, voices.rs | ✅ | ✅ | ✅ | ✅ |
| Y04 | 音色 50 種・BGM/効果音の個別選択・試聴 | 31 | voices.rs, audio.rs, main.rs | ✅ | ✅ | ✅ | 👀（試聴未実施） |
| Y05 | 背景 10 種 | 32 | background.rs | ✅ | ✅ | − | 👀 |
| Y06 | 表示言語 日本語 / English | 33 | lang.rs ほか全画面 | ✅ | ✅ | ✅ | 👀 |
| Y07 | 淡く柔らかいブロック描画 | 34 | render.rs | ✅ | ✅ | − | 👀 |
| Y08 | HOLD の数 0〜5 | 36 | game/mod.rs, ai.rs, render.rs | ✅ | ✅ | ✅ | ✅ |
| Y09 | メニューのキーリピート・設定 5 ページ化 | 37 | input.rs, menu.rs | ✅ | ✅ | ✅ | 👀 |

## 4.4 v4.1 進捗（ポーズ中の設定・連続消し）

| ID | 機能 | 仕様書章 | 実装ファイル | 設計 | 実装 | テスト | 状態 |
|---|---|---|---|---|---|---|---|
| Z01 | 一時停止中の設定変更・即時反映 | 38 | main.rs, session.rs, settings.rs, render.rs | ✅ | ✅ | ✅ | 👀 |
| Z02 | 連続消し倍率 | 39 | game/garbage.rs, game/mod.rs, settings.rs | ✅ | ✅ | ✅ | 👀 |
| Z03 | x1〜x4 表記 | 40 | game/scoring.rs | ✅ | ✅ | ✅ | 👀 |
| Z04 | 連続消し行数の表示（5 秒保持） | 41 | game/mod.rs, render.rs | ✅ | ✅ | ✅ | 👀 |

## 4.5 v4.2 進捗（AI 先読み）

| ID | 機能 | 仕様書章 | 実装ファイル | 設計 | 実装 | テスト | 状態 |
|---|---|---|---|---|---|---|---|
| A01 | 先読みの深さ・幅 0〜20（ビーム探索） | 43 | ai.rs, game/mod.rs | ✅ | ✅ | ✅ | ✅ |
| A02 | 設定項目・保存・プリセット | 43 | settings.rs, ai.rs | ✅ | ✅ | ✅ | ✅ |
| A03 | AI 思考の別スレッド化 | 44 | ai.rs | ✅ | ✅ | ✅ | 👀 |

## 5. 課題・決定事項ログ

| 日付 | 種別 | 内容 |
|---|---|---|
| 2026-12-02 | 決定 | ツールチェーンは VS Build Tools 不要の GNU を採用 |
| 2026-12-02 | 決定 | 商標配慮のためタイトルは「BLOCKFALL」。ゲームルールはガイドライン準拠。4ライン消去の表示名は「TETRA」 |
| 2026-12-02 | 決定 | ARE・ライン消去遅延は 0 とする |
| 2026-12-02 | 課題→解決 | GNU 同梱 MinGW に `libimm32.a` が無くリンク失敗。winapi-x86_64-pc-windows-gnu クレート（MIT/Apache-2.0）の import lib を `lib/gnu/libimm32.a` に同梱し、`build.rs` でリンクパスに追加 |
| 2026-12-02 | 残課題 | プレイ中画面（ゴースト・Hold/Next・アクション表示・ポーズ/ゲームオーバー）の目視確認 |
| 2026-12-02 | 決定 | v2.0: 効果音・BGM は起動時に波形合成（音声ファイル非同梱・オリジナル曲） |
| 2026-12-02 | 決定 | AI vs AI は同じミノ順・同じ設定だと完全に同じ動きになるため、AI 設定を A（VS AI 相手 / 左）と B（右）の2系統にした |
| 2026-12-02 | 課題→解決 | 即時操作（MOVE 0ms）の AI が同一フレームでホールド→設置すると、次のミノで操作を止める不具合 → 修正し、300 ミノ耐久テストを追加 |
| 2026-12-02 | 追加 | 起動オプション ``--watch``（AI vs AI を即開始） |
| 2026-12-02 | 残課題 | 対戦・設定画面・演出・サウンドの実機目視/試聴確認（タイトル画面と設定画面の描画は確認済み） |
| 2026-12-02 | 決定 | v2.1: 全テーマを明るい配色に変更（旧 CLASSIC / NEON / SUNSET / OCEAN は廃止し SKY / SAKURA / MINT / SUNNY を追加）。保存済みの旧テーマ名は既定の SKY に戻る |
| 2026-12-02 | 決定 | v2.1: 文字は Windows 標準フォント（BIZ UDゴシック Bold 優先）を使用し、UI を日本語化 |
| 2026-12-02 | 決定 | v2.1: 音源から矩形波・三角波を削除（型ごと廃止）。FM の高音域の折り返しノイズ対策でサンプルレートを 44.1kHz に変更 |
| 2026-12-02 | 残課題 | v2.1 の見た目（明るい配色・日本語フォント）と音の実機確認 |
| 2026-12-02 | 決定 | v3.0: 攻撃先は生存中の他プレイヤーからランダム。順位はトップアウト時の生存人数 |
| 2026-12-02 | 決定 | v3.0: 旧モード「AI と対戦」「2人で対戦」「AI 同士の観戦」は「対戦」（対戦設定画面）に統合。旧設定「画面の揺れ」「パーティクル」は落下演出・行消去演出に統合 |
| 2026-12-02 | 決定 | v3.0: ウィンドウをサイズ変更可能にし、人数・盤面サイズ・NEXT 数から毎フレーム自動レイアウト |
| 2026-12-02 | 残課題 | v3.0 の画面（対戦設定画面、3〜8 人時のレイアウト、各演出設定）の目視確認。実行中のゲームがあったためリリース版 exe は未更新（ゲーム終了後に再ビルドが必要） |
| 2026-12-02 | 決定 | v4.0: 音源をすべて加算合成ウェーブテーブル（柔らかい持続音）に変更。FM・撥弦は廃止。音色は 10 系統×5 キャラクター＝50 種 |
| 2026-12-02 | 課題→解決 | 2 声デチューンのうなりで音量が周期的に深く落ちる → 中央の発振器を加えた 3 声構成に変更 |
| 2026-12-02 | 決定 | v4.0: 設定画面を 表示 / ゲーム / サウンド / AI A / AI B の 5 ページに再編 |
| 2026-12-02 | 残課題 | v4.0 の見た目（淡いブロック・背景 10 種・英語表示）と音色の試聴確認 |
| 2026-12-02 | 変更 | ブロックの外形をセル全体の正方形にし、ブロック間の隙間を無くした（§34） |
| 2026-12-03 | 決定 | v4.1: 連続消し回数はアクション表示から外し、専用の連続消しパネル（回数・合計行数）に一本化 |
| 2026-12-03 | 残課題 | v4.1 の画面（ポーズ中の設定画面、連続消しパネル）の目視確認 |
| 2026-12-03 | 決定 | v4.2: AI 先読みをビーム探索（深さ・幅 0〜20）に変更。旧 on/off 設定は深さ 1・幅 6 として読み込む |
| 2026-12-03 | 課題→解決 | 深さ 20・幅 20 で約 120 ms/手の思考が画面を止めていた → v4.3 で別スレッド化（§44） |
| 2026-12-06 | 確認 | Linux 仮想ディスプレイで起動し、タイトル・マラソン・ポーズ・対戦設定・設定・2/3/4/8 人対戦の画面を目視確認（音は出力装置が無く未確認） |
| 2026-12-06 | 課題→解決 | Windows 以外で日本語が表示されない → Linux / macOS の日本語フォントを候補に追加 |
| 2026-12-06 | 課題→解決 | 多人数対戦でプレイヤー名が NEXT 見出しや出現直後のミノと重なる → 盤面幅に合わせて縮小・省略し、最前面に描画 |
| 2026-12-06 | 変更 | 少人数時に盤面を大きく表示（HOLD/NEXT 欄の幅の自動縮小と見出し帯の利用、§28） |
| 2026-12-06 | 変更 | 4 人など欄を狭めた時の文字が小さすぎた → 文字の縮小を緩め、最小サイズを引き上げ（§28） |
| 2026-12-12 | 決定 | Cargo.toml のバージョンを仕様書の版番号に合わせて 4.4.0 に変更（GitHub Releases の v4.4 と対応） |
