# ADR 0094: egui・eframe のフォーク・フィーチャー `gpui-gui` を外し、gpui の窓を既定にする

- ステータス: 承認（[v2.0 開発計画](../01_development-plan.md) §6 の G4。オーナー指示 2026-12-22「A で進めてください」— egui は消し、境界だけを残す）。[ADR 0088](../../v1.1/decisions/0088-keep-the-eframe-fork.md)（フォークを持ち続ける）を置き換え、[ADR 0090](0090-gpui-gui-feature.md)（フィーチャー `gpui-gui`）を終わらせる
- 日付: 2026-12-22
- 作成: Claude Code（AI モデル: claude-fable-5-2）／レビュー・承認: オーナー
- 関連: [ADR 0089](0089-gui-framework-gpui.md)（gpui への載せ替え）、[ADR 0093](0093-gui-drawing-layer.md)（描く層の境界）、[ADR 0040](../../v0.2/decisions/0040-menu-icons-rasterized-at-build-time.md)（メニューアイコンのラスタライズ）、[ADR 0055](../../v0.5/decisions/0055-accesskit-for-child-viewports.md)（フォークの発端）

## 文脈

G1〜G3 で、gpui の GUI スレッド・ログウィンドウ・設定ウィンドウがそろった。その間は既定のビルドを egui のままにし、`--features gpui-gui` で gpui 版に切り替えていた（ADR 0090）。ADR 0090 は自分の期限を G4 と定めている。

移行の動機は 2 つあった（オーナー、2026-12-22）: eframe のフォークをやめること、gpui を試すこと。

## 決定

### 決定 1 — gpui の窓を既定にし、フィーチャー `gpui-gui` をなくす

`gpui`・`gpui-component`・`gpui-kit-assets`・`gpui_platform`・`futures-channel`・`futures-util` を必須の依存にする。フィーチャーは `test-inject` だけが残る。`main.rs` の `mod gui`・`mod theme` に付けていた `allow(dead_code)`（ADR 0090 決定 2 の例外）を消す。

### 決定 2 — egui のコードと依存を消す

- 依存: `eframe`、`winit`、`[patch.crates-io]` の `eframe`（フォーク `DaikiSuganuma/egui` の `accesskit-child-viewports-0.36` ブランチ）
- コード: `gui/egui_host.rs`、`config_window/` の egui の描画（`edit_general.rs`・`help.rs`・`widgets.rs` の全部と、残りのファイルの描画部分）、`log.rs` の窓、`icons.rs` のテクスチャー、`theme.rs` の egui の色、`state.rs` の `wake_context`

消したあとの GUI の構成は ADR 0093 が定める。

### 決定 3 — フォークの運用を終える

ADR 0088 が定めた「egui のリリースごとにフォークを載せ替える」運用を終える。手順ノート（`docs/v1.1/notes/20261029_eframe-fork-maintenance.md`）は v1.1 の記録として残すが、もう従う手順ではない。GitHub 上のフォークのリポジトリは WinRemap のビルドから参照されなくなる。**リポジトリを消すかどうかはオーナーが決める**（過去のタグのビルドには要る）。

### 決定 4 — 窓のアイコンはビルド時に画素にしない

egui は SVG を描けなかったので、`build.rs` が窓のアイコン 24 個を白い RGBA にして埋め込み、描くときに色を付けていた。gpui は SVG を描くので、SVG をそのまま埋め込む（`gui/icons.rs`）。`build.rs` のラスタライズは**トレイメニューの 5 個だけ**になる（Win32 のメニューは画素を要る。ADR 0040 のこの部分は変わらない）。

### 決定 5 — トレイメニュー見出しのアプリアイコンは exe のリソースから取る

メニュー先頭の見出しのアイコンは、16 px の PNG を `eframe::icon_data` でデコードしていた。eframe が無くなるので、**exe に埋め込んであるアイコンリソース（序数 1）を 16×16 で読む**（`tray_icon::menu::Icon::from_resource`）。PNG のデコーダーを依存に足さずに済み、トレイアイコンと同じ絵の出どころになる。

## 理由

- **フォークをやめられる。** upstream の PR は返事のないまま閉じられ（ADR 0074 追記）、egui が上がるたびに手で載せ替える必要があった。gpui は子ウィンドウのアクセシビリティを自分で持っているので、パッチが要らない
- **2 つの GUI を持ち続けない。** 画面を変えるたびに 2 か所を直し、UI テストを 2 通り走らせる状態は、移行の間だけのものとして始めた
- **`cargo tree` から egui・eframe・winit・glow が消える。**

## 却下した代替案

- **egui 版も残してビルド時に選べるままにする** — ADR 0093 の却下案と同じ。フォークが残る
- **`image` や `png` クレートを直接の依存にして PNG をデコードする**（決定 5） — どちらも gpui の依存としてツリーにはあるが、WinRemap のコードから使う理由がアイコン 1 枚のためだけになる。リソースから読めば依存の行が増えない

## 影響・補足

- **既定の exe が DPI 対応になる。** gpui のマニフェストが埋め込まれ、起動時から DPI 対応で動く。オーバーレイのスレッドは非対応のコンテキストに固定してある（[ADR 0091](0091-overlay-threads-stay-dpi-unaware.md)）。150% での実機確認は受け入れ（G6）で行う
- **exe が大きくなる。** 数値は開発計画 §14 に記録する。オーナーは上限を設けないと決めている（計画 §8 の 5）
- **CI**: `gpui-gui` 用の clippy・テスト・リリースビルドの 3 ステップを消す。既定のビルドがそれを兼ねる。リリースビルドが `fxc.exe` を要る点は変わらない（計画 §10.3）
- **UI テスト**: ランナーの `-Gpui` と検査の `Gpui` 指定を消す。`10-gpui-shell`・`11-gpui-edit` は `all` に入る
- egui を前提にした過去の ADR（0030・0034・0035・0037・0055・0074・0088 など）は書き換えない。経緯の記録である
- `docs/06_icon-assets.md` の「`src/tray.rs` が `kbd-enabled-16.png` を使う」という行を直す（決定 5）
