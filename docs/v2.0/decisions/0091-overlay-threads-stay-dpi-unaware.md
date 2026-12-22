# ADR 0091: オーバーレイを持つスレッドは DPI 非対応のコンテキストに固定する

- ステータス: 承認（[v2.0 開発計画](../01_development-plan.md) §10.2 の対策。オーナーは 2026-12-22 に計画の着手を決めた）。**実機（拡大表示の画面）での目視は未実施**で、v2.0 の受け入れで確かめる
- 日付: 2026-12-22
- 作成: Claude Code（AI モデル: claude-fable-5-2）／レビュー・承認: オーナー
- 関連: [ADR 0022](../../v0.1/decisions/0022-ime-indicator-getwindowrect.md)（オーバーレイの位置は `GetWindowRect` で求める — DPI 非対応が前提）、[ADR 0076](../../v1.0/decisions/0076-read-cursors-unscaled.md)（カーソルを DPI 非対応のコンテキストで読む）、[ADR 0089](0089-gui-framework-gpui.md)
- 参照: <https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setthreaddpiawarenesscontext>、<https://learn.microsoft.com/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows>

## 文脈

IME インジケーターのパネル（`ime_indicator/overlay.rs`）とマクロ記憶のバナー（`macro_record/banner.rs`）は、**DPI 非対応のプロセス**を前提に書かれている。大きさも位置も拡大前のピクセルで計算し、拡大表示の画面では Windows がウィンドウを引き伸ばす。96 ピクセルのパネルは 150% の画面で 144 ピクセルになる。

この前提は 2 つの場面で崩れる。

1. **gpui 版**（ADR 0089）。gpui は exe にマニフェストを埋め込み、プロセスは起動した瞬間から PerMonitorV2 になる。パネルの窓は DPI 対応のコンテキストで作られ、Windows は引き伸ばさない。150% の画面でパネルと文字が 2/3 の大きさになる
2. **今の egui 版でも**、設定かログを一度開いたあと。winit がイベントループを作るときにプロセスを DPI 対応にする。そのあとで機能スレッドが作り直されると（設定の編集で機能を切り替えたとき）、新しい窓は DPI 対応になる。**この場面を実機で再現して確かめてはいない** — コードと Windows の仕様から読み取ったものである

## 決定

`ime-indicator` と `macro-record` のスレッドは、窓を作る前に `SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE)` を呼び、スレッドが終わるまでそのままにする。呼ぶ関数は `thread_msg::pin_thread_dpi_unaware` に 1 つ置き、`Overlay::create` と `Banner::create` の先頭から呼ぶ。

既定のビルドにも gpui 版にも入れる。

## 理由

- **パネルの大きさが、プロセスの DPI 対応がいつ宣言されたかに左右されなくなる。** 今の見た目（引き伸ばされた大きさ）がそのまま保たれる
- **スレッド単位の設定なので、ほかに波及しない。** GUI スレッド、メインスレッド（フック・トレイ）のコンテキストは変わらない
- **変更が小さい。** 関数 1 つと呼び出し 2 行。`thread_msg.rs` はすでに unsafe 許可リストにあり、一覧は変わらない
- カーソルの着色（`cursor/`）は同じスレッドから呼ばれるが、もともと `Unscaled` で読む間だけ DPI 非対応に切り替えて元に戻している（ADR 0076）。元のコンテキストが最初から非対応になるだけで、動きは同じである

## 却下した代替案

- **パネルを DPI 対応に書き直す**（大きさを DPI で掛け、くっきり描く）— 見た目が良くなるが、位置の計算（ADR 0022）と文字の大きさをすべて見直すことになり、移行とは別の仕事である。やるなら別の ADR で
- **gpui のマニフェストを外す** — gpui-component が gpui を既定フィーチャーのまま依存するので、gpui-component を使うなら外せない。外せたとしても、gpui の窓が DPI 非対応になってぼやける
- **何もしない** — gpui 版で、拡大表示の画面のパネルが小さくなる。オーナーの画面は 150% である

## 影響・補足

- 既定のビルドで変わる可能性があるのは「文脈」の 2 の場面だけで、変わる向きは「起動直後と同じ大きさに揃う」である
- `tests/unsafe-allowlist.txt` の `src/thread_msg.rs` の行に、この ADR を書き足す
