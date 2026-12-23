# docs/ — ドキュメント構成

- 作成日: 2026-07-20（旧 `docs/decisions/README.md` を改組）
- 作成: Claude Code（AI モデル: claude-fable-5）／レビュー・承認: オーナー

## 構成ルール（オーナー決定 2026-07-20）

- **docs 直下**: アプリ全体の設計・バージョン非依存の規約と、本索引のみを置く
- **細かい仕様・開発計画・作業文書**: リリースバージョンのフォルダ（`v0.1/`、`v0.2/`、…）へ置く
- **decisions / notes**: 各バージョンフォルダの配下に置く。新バージョンのフォルダは、保存すべき文書ができた時点で作成する
- **番号プレフィックス**: 読むべき順序を示す。各バージョンフォルダ内では `01_` から振り直す（docs 直下の番号とは独立）
- 迷ったらオーナーに確認する

## docs 直下（アプリ全体）

| 文書 | 内容 |
|---|---|
| [01_project-brief.md](01_project-brief.md) | 開発経緯・要件・アーキテクチャ・不変条件（一次資料） |
| [02_rust-guidelines.md](02_rust-guidelines.md) | Rust 開発の作法（バージョン非依存） |
| [03_release-operations.md](03_release-operations.md) | リリース運用手順（オーナー向けランブック） |
| [04_git-branching.md](04_git-branching.md) | Git ブランチ運用（git-flow の適用。マージは常に `--no-ff`） |
| [05_ui-test-automation.md](05_ui-test-automation.md) | UI テスト自動化（VM ＋ AI エージェント）の使い方。実行入口は `tests/ui/` |
| [06_icon-assets.md](06_icon-assets.md) | アイコン素材の作り方と再生成。正本と生成物の別、サイズの割り当て、Illustrator の設定と描画のルール。**アイコンを描き替える前に必ず読む** |
| [decisions-index.md](decisions-index.md) | ADR の通し索引（番号・題・版・ステータス）。**新しい ADR を書いたら 1 行足す** |

## バージョン別

| フォルダ | 内容 |
|---|---|
| [v0.1/](v0.1/) | v0.1.0 の開発計画（01）、設定仕様（02）、受け入れチェックリスト（03）、アイコン（04）、IME インジケーター設計・計画（05・06）、decisions/（ADR 0001-0028）、notes/ |
| [v0.2/](v0.2/) | v0.2 開発計画（[01_development-plan.md](v0.2/01_development-plan.md)）、GUI フレームワーク比較調査（[02_gui-framework-study.md](v0.2/02_gui-framework-study.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.2/03_acceptance-checklist.md)）、設定 GUI 設計書（[04_config-gui-design.md](v0.2/04_config-gui-design.md)）、decisions/（ADR 0029-0042） |
| [v0.3/](v0.3/) | v0.3 開発計画（[01_development-plan.md](v0.3/01_development-plan.md)）、マクロ記憶機能設計書（[02_macro-record-design.md](v0.3/02_macro-record-design.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.3/03_acceptance-checklist.md)）、decisions/（ADR 0043-0048）。スコープはマクロ記憶機能・winget/scoop 対応・README/ヘルプサイト反映 |
| [v0.4/](v0.4/) | v0.4 開発計画（[01_development-plan.md](v0.4/01_development-plan.md)）、設定 GUI 編集設計書（[02_config-editing-design.md](v0.4/02_config-editing-design.md)、v0.2 設計書 B2〜B4 の現行コードへの追補）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.4/03_acceptance-checklist.md)）、設定 GUI 画面設計書（[04_config-editing-screens.md](v0.4/04_config-editing-screens.md)、画面レイアウト）、decisions/（ADR 0049-）、notes/（[winget 初回提出の検証失敗と v0.4.0 での再提出](v0.4/notes/20260723_winget-0.3.0-validation.md)）。スコープは設定 GUI 編集（B2〜B5）・ログへの入力/制御文字コード表示・README/ヘルプサイト反映。設定 GUI の全体設計は [v0.2/04_config-gui-design.md](v0.2/04_config-gui-design.md) を継続使用 |
| [v0.5/](v0.5/) | v0.5 開発計画（[01_development-plan.md](v0.5/01_development-plan.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.5/03_acceptance-checklist.md)）、decisions/（ADR 0055-0058）、notes/。スコープは v0.4 からの持ち越し 3 件（ログの文字コード・制御コード表示、UI テストの決定論化、v0.1〜v0.3 の受け入れ回帰） |
| [v0.6/](v0.6/) | v0.6 開発計画（[01_development-plan.md](v0.6/01_development-plan.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.6/03_acceptance-checklist.md)）、decisions/（ADR 0059-0062）、notes/（[ストア掲載情報の草案](v0.6/notes/20260729_store-listing.md)）。スコープは Microsoft Store（MSIX）対応 — SmartScreen の警告を消せる唯一の配信経路だという調査結果に基づく |
| [v0.7/](v0.7/) | v0.7 開発計画（[01_development-plan.md](v0.7/01_development-plan.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.7/03_acceptance-checklist.md)）、decisions/（ADR 0063-0065）、notes/（[キーボード配列の実測](v0.7/notes/20260731_layout-probe.md)、[前面アプリ検出の競合状態](v0.7/notes/20260801_foreground-race.md)）。スコープは記号（OEM）キー対応と、UI テストの操作系の winapp CLI への移行。**2026-08-02 リリース** |
| [v0.8/](v0.8/) | v0.8 開発計画（[01_development-plan.md](v0.8/01_development-plan.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.8/03_acceptance-checklist.md)）、decisions/（ADR 0066-0072）、notes/（[M-2 空の I ビームの調査](v0.8/notes/20260809_m2-empty-ibeam.md)、[ストア掲載情報 0.8.0](v0.8/notes/20260809_store-listing-0.8.0.md)）。スコープはヘルプサイトの Zola 化・IME の状態をマウスカーソルの色で示す・`--debug` の `AllocConsole` 化・受け入れテストの対話化。**2026-08-09 リリース** |
| [v0.9/](v0.9/) | v0.9 開発計画（[01_development-plan.md](v0.9/01_development-plan.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v0.9/03_acceptance-checklist.md)）、decisions/（ADR 0073-0075）、notes/（[ストア掲載情報 0.9.0](v0.9/notes/20260814_store-listing-0.9.0.md)、[v1.0.0 の方針](v0.9/notes/20260814_v1.0-policy.md)）。スコープは v0.8 で見つかった宿題の片付け — M-2（空の I ビーム）の根治・egui 0.36.1 への載せ替えと upstream PR・MSIX アイコン修正・受け入れとリリース運用の穴塞ぎ。利用者から見える新機能は無し。**2026-08-14 リリース** |
| [v1.0/](v1.0/) | v1.0 開発計画（[01_development-plan.md](v1.0/01_development-plan.md)）、受け入れチェックリスト（[03_acceptance-checklist.md](v1.0/03_acceptance-checklist.md)）、[Windows トレイアイコン重複防止と表示仕様](v1.0/04_Windows%20トレイアイコン重複防止と表示仕様.md)（外部 AI の調査レポートに実機検証を追記したもの。ADR 0080・0081 の元資料）、decisions/（ADR 0076-0079）。使っていて気づいたことを直した版 — 拡大表示での I ビームの着色・設定ファイルの引き継ぎ・アドレスバーのパスの省略・トレイのメニューへのファイル名。移行の基準は [v0.9/notes/20260814_v1.0-policy.md](v0.9/notes/20260814_v1.0-policy.md)（**2026-08-16 に前倒しを決定**、開発計画 §1）。**2026-08-16 リリース** |
| [v1.0.1/](v1.0.1/) | 受け入れチェックリスト（[03_acceptance-checklist.md](v1.0.1/03_acceptance-checklist.md)）、decisions/（ADR 0080-0082）、notes/（[リリースノート 1.0.1](v1.0.1/notes/20260914_release-notes-1.0.1.md)、[ストア掲載情報 1.0.1](v1.0.1/notes/20260914_store-listing-1.0.1.md)、[CapsLock → LCtrl で Ctrl が押しっぱなしになる調査](v1.0.1/notes/20260923_capslock-lctrl-japanese-keyboard.md)）。**2026-09-14 リリース。修正だけの版** — v1.0.0 のリリース後に気づいたトレイまわりの 2 件（アイコンが青い塗りつぶしに見える／表示名が小文字の `winremap`）。利用者から見える新機能が無いので SemVer どおりパッチとする（オーナー決定 2026-08-17）。**この版に開発計画（01）は無い** — 計画を書くほどのスコープが無いことがパッチである理由なので、**フォルダーが 3 桁なのは初めてだが正しい** |
| [v1.1/](v1.1/) | v1.1 開発計画（[01_development-plan.md](v1.1/01_development-plan.md)、**2026-10-29 承認**）。スコープはリファクタリング — カテゴリー別（コア／フック層／機能スレッド／GUI／起動／テスト／ビルド／ドキュメント）の棚卸しと方向性、施策一覧（A1〜H7）、マイルストーン M0〜M5。受け入れチェックリスト（[03_acceptance-checklist.md](v1.1/03_acceptance-checklist.md)、R-1〜R-4 を新設）、decisions/（ADR 0083-0088）、notes/（[eframe フォークの載せ替え手順](v1.1/notes/20261029_eframe-fork-maintenance.md)）。利用者から見える機能変更は無し。**この版は出さない**（オーナー決定 2026-12-22。2026-10-29 の「機能を入れない版として出す」を置き換える）。中身は `develop` に残り、v2.0 に含めて出す |
| [v2.0/](v2.0/) | v2.0 開発計画（[01_development-plan.md](v2.0/01_development-plan.md)、**2026-12-22 着手を決定**）。スコープは設定 GUI・ログウィンドウの egui から gpui への移行 — 動作確認の記録、費用、影響範囲、マイルストーン G0〜G6。G0 の記録（§10）、G1〜G6 の記録（§11〜§16）、受け入れチェックリスト（[03_acceptance-checklist.md](v2.0/03_acceptance-checklist.md)）、egui と gpui の比較（[04_egui-gpui-comparison.md](v2.0/04_egui-gpui-comparison.md)）、decisions/（ADR 0089-0095）、notes/（[gpui の試作](v2.0/notes/20261222_gpui-probe/)）。v1.1 のリファクタリングを含めて出した。**2026-12-23 リリース** |
| [v2.1/](v2.1/) | v2.1 開発計画（[01_development-plan.md](v2.1/01_development-plan.md)、**2026-12-24 承認**）。スコープはリファクタリングと小さな不具合の修正 — カテゴリー別（コア／フック層／機能スレッド／GUI／起動／テスト／ビルド／ドキュメント）の棚卸し、施策一覧（A11〜H14、不具合の修正は X1〜X9 に分離）、マイルストーン M0〜M6、次の版で棚卸しをやり直す手順 |

設定ファイルの利用者向け説明は、docs ではなく[ヘルプサイト](../site/)（GitHub Pages）で分かりやすく提供する運用とする（詳細仕様書 `v0.1/02_config-spec.md` は開発者向け）。

## ADR（Architecture Decision Record）の規約

ADR とは「なぜその設計にしたか」「却下した代替案は何か」を 1 判断 1 ファイルで残すドキュメント形式のこと。各バージョンフォルダの `decisions/` に置く。

- ファイル名: `NNNN-短い-スラッグ.md`（連番はバージョンをまたいで通し番号）
- 必須内容: ステータス / 日付 / 作成（AI モデル名）/ 文脈 / 決定 / 理由 / 却下した代替案
- 新しい設計判断（クレート追加、仕様変更、アルゴリズム選択）を行うたびに 1 件追加する（AGENTS.md ワークフロー 2）
- 過去の ADR は書き換えず、決定を覆す場合は新しい ADR で上書きし、旧 ADR のステータスを「superseded by NNNN」に変更する
- 新しい ADR を書いたら [decisions-index.md](decisions-index.md) に 1 行足す（v1.1 開発計画 H4）
