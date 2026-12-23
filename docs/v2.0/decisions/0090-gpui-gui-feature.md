# ADR 0090: gpui への移行の間、gpui 版の GUI を Cargo フィーチャー `gpui-gui` で切り替える

- ステータス: 終了（2026-12-22。この ADR が自分で定めた期限の G4 に達し、[ADR 0094](0094-remove-egui.md) がフィーチャーと `allow` を消した）。元のステータス: 承認（[v2.0 開発計画](../01_development-plan.md) §6「G1〜G3 の間は egui 版を消さず、Cargo のフィーチャーで切り替えられるようにする」の実装。オーナーは 2026-12-22 に計画の着手を決めた）
- 日付: 2026-12-22
- 作成: Claude Code（AI モデル: claude-fable-5-2）／レビュー・承認: オーナー
- 関連: [ADR 0089](0089-gui-framework-gpui.md)（gpui への載せ替え）、[ADR 0053](../../v0.4/decisions/0053-test-inject-mode.md)（既定 OFF のフィーチャーの前例）

## 文脈

設定ウィンドウとログウィンドウを egui から gpui へ書き直す（ADR 0089）。約 4,000 行あり、1 つのブランチでは終わらない。その間 `develop` が「どちらの GUI も動かない」状態を通ると、UI テストも受け入れも止まり、移行をやめる判断もできなくなる。

## 決定

### 決定 1 — 既定 OFF のフィーチャー `gpui-gui` で GUI スレッドのホストを切り替える

- フィーチャーなし（既定）: これまでどおり egui。`gui/egui_host.rs` が eframe のループを回す。**出荷するバイナリはこれ**
- `--features gpui-gui`: `gui/gpui_host.rs` が gpui のループを回す
- 切り替わるのは `gui/mod.rs` の 1 か所（`use … as host`）。`gui::open_config` などの公開 API、`CONFIG_OPEN` などのフラグ、ログのバッファは両方で同じものを使う

### 決定 2 — gpui 版でも egui のコードはコンパイルし続け、到達しないことを許す

gpui 版のビルドでは、egui の窓（`config_window/`・`log.rs` の描画・`icons.rs`・`watch.rs`）と `theme.rs` の egui 向けの関数はコンパイルされるが呼ばれない。このため `main.rs` の `mod gui` と `mod theme` に **`#[cfg_attr(feature = "gpui-gui", allow(dead_code))]`** を付ける。

これは `docs/02_rust-guidelines.md` §1 の「`#[allow]` は関数単位より広いスコープに付けない」の**例外**である。期限は G4（egui を消してフィーチャーをなくすとき）で、そのときこの 2 行も消す。既定のビルドには何の `allow` も足していない。

### 決定 3 — 依存クレート

| クレート | 版 | なぜ |
|---|---|---|
| `gpui`・`gpui_platform` | `=0.3.0` | ADR 0089。版は完全に固定する |
| `futures-channel`・`futures-util` | 0.3.34 | GUI スレッドを起こすチャンネル。gpui のタスクが待て、別スレッドから送れるものが要る。どちらも gpui 自身の依存で、ツリーは増えない。`MIT OR Apache-2.0` |

すべて `optional` で、`gpui-gui` を付けたときだけビルドされる。`eframe`・`winit` は G4 まで必須のままにする（gpui 版でも egui のコードをコンパイルするため）。

### 決定 4 — CI と UI テスト

- CI に `gpui-gui` の clippy・テスト・リリースビルドを足す。`test-inject` と同じ理由で、既定 OFF のものは放っておくと腐る
- UI テストのランナーに `-Gpui` を足し、検査 `10-gpui-shell` を置く。`all` には入れない（`all` は既定のビルドの窓を読む検査の集まり）

## 理由

- **いつでも戻れる。** フィーチャーを付けなければ egui 版で、v1.1 の受け入れで確かめた状態と同じである。移行をやめるなら `gui/gpui_host.rs` とフィーチャーを消せば済む
- **窓を 1 枚ずつ移せる。** ログ（G2）を先に移し、設定（G3）は後にする、という順序が取れる
- **`allow` を広く付けるのは、細かく `cfg` を付けるより嘘が少ない。** egui のモジュールを `#[cfg(not(feature = "gpui-gui"))]` で外すと、`state.rs`・`theme.rs`・`log.rs` に残る「egui からしか呼ばれない関数」を 1 つずつ `cfg` で外すことになり、消す予定のコードのために `cfg` が数十か所に散る

## 却下した代替案

- **長いブランチで移行し、終わってから `develop` に入れる** — その間 `develop` の変更と離れ続け、UI テストを通せるのは最後の 1 回だけになる
- **既定フィーチャーを `egui-gui` にし、`eframe` を optional にする** — gpui 版のビルドが `--no-default-features --features gpui-gui` になり、`test-inject` との組み合わせも含めて CI とランナーの指定が増える。eframe をビルドする時間は節約できるが、G4 までの間だけの話である
- **egui のモジュールを 1 つずつ `cfg` で外す** — 上の「理由」の 3 点目

## 影響・補足

- `Cargo.lock` に gpui の依存が入り、パッケージ数が増える。既定のビルドがコンパイルするものは変わらない
- gpui 版の exe には gpui のマニフェストが埋め込まれ、起動時から DPI 対応になる。既定のビルドには埋め込まれない（[ADR 0091](0091-overlay-threads-stay-dpi-unaware.md)）
- gpui 版の exe は 14.1 MB（G1 の時点、窓は空）。既定のビルドは 9.90 MB のまま
