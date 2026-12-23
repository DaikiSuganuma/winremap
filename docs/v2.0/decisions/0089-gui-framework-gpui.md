# ADR 0089: 設定 GUI とログウィンドウのフレームワークを egui から gpui に載せ替える

- ステータス: **承認**（オーナー決定 2026-12-22。G0 の最後の項目だった日本語 IME の実打鍵をオーナーが確かめ、3 点とも通った）
- 日付: 2026-12-22
- 作成: Claude Code（AI モデル: claude-fable-5-2）／レビュー・承認: オーナー
- 置き換える ADR: [0030](../../v0.2/decisions/0030-config-gui-framework-egui.md)（egui の採用）。[0034](../../v0.2/decisions/0034-ime-preedit-underline-visuals.md)・[0035](../../v0.2/decisions/0035-gui-single-event-loop-multi-viewport.md)・[0037](../../v0.2/decisions/0037-gui-invisible-host-viewport.md)・[0055](../../v0.5/decisions/0055-accesskit-for-child-viewports.md)・[0074](../../v0.9/decisions/0074-egui-0-36-and-the-upstream-pr.md)・[0088](../../v1.1/decisions/0088-keep-the-eframe-fork.md) は egui に固有の決定で、egui を外すマイルストーン（G4）で役目を終える
- 根拠: [v2.0 開発計画](../01_development-plan.md)（動作確認 §2、費用 §3、G0 の記録 §10）
- 参照: <https://github.com/zed-industries/gpui>、<https://crates.io/crates/gpui/0.3.0>、<https://crates.io/crates/gpui-component/1.1.0>

## 文脈

設定 GUI とログウィンドウは egui（eframe 0.36.1）で書かれている（ADR 0030）。UI テストは UI Automation で窓を読むが（ADR 0064）、eframe はルートのビューポートにしか AccessKit を付けないので、子ビューポートにも付ける 1 変更を載せた eframe のフォークを `[patch.crates-io]` で使っている。上流への PR は閉じられ、フォークは egui の minor が上がるたびに手で載せ替えると決めた（ADR 0088）。

オーナーの動機は 2 つである（2026-12-22）。**このフォークをやめたい。gpui を試したい。**

ADR 0030 は gpui-component を 4 つの理由で却下していた。git 依存で版を固定できない、メインスレッドを取る設計でトレイ・フックと共存できる実績が無い、バイナリが最大、Windows 対応が新しく日本語 IME の不具合報告がある。前の 2 つは gpui 0.3.0（2026-12-09、crates.io）で事情が変わった。

## 決定

**設定ウィンドウとログウィンドウを gpui 0.3.0 で書き直し、eframe・winit への依存と eframe のフォークを外す。** v2.0 で行う。

- GUI は今と同じく専用のスレッドで、初めて開くときに起こす。メインスレッド（フックのメッセージループ）には触らない
- `QuitMode::Explicit` でウィンドウ 0 枚のまま常駐させ、不可視のホストウィンドウ（ADR 0037）をやめる
- gpui と、使う場合は gpui-component の版を `=` で固定する
- gpui が埋め込むマニフェストでプロセスが起動時から DPI 対応になるので、IME インジケーターとマクロ記憶のスレッドは DPI 非対応のコンテキストに固定し、オーバーレイとバナーの大きさを今と同じに保つ
- 部品に gpui-component を使うか、gpui-base か gpui だけで書くかは、この ADR では決めない。G3（設定ウィンドウ）に入るときに決める（オーナー決定 2026-12-22、開発計画 §10.5）
- 移行の間（G1〜G3）は egui 版を既定のまま残し、Cargo のフィーチャーで gpui 版に切り替えられるようにする。既定を入れ替えて egui を消すのは G4

## 理由

- **フォークが要らなくなる。** gpui は全ウィンドウに AccessKit を付ける。試作で、設定とログの両方の部品が UI Automation から見え、Invoke と Toggle が効くことを確かめた（ホストと UI テストの VM の両方）
- **不変条件に触れない。** 試作で、gpui がメインスレッド以外で動くこと、ウィンドウ 0 枚で CPU を使わずに常駐することを確かめた。フック・エンジン・キーマップのコードは変えない
- **egui のための回り道が消える。** 不可視ホスト、ホストの 200 ms ごとの再描画、`winit` の版合わせ、日本語フォントの登録
- **ライセンスは合う。** gpui・gpui-component とも Apache-2.0。Windows 向けの依存ツリーに GPL・LGPL のみのクレートは無い

## 引き受ける費用

- **exe が約 10 MB から 13 MB 以上になる。** gpui-component を使うと 27〜30 MB の見込み。上限は設けない（オーナー決定 2026-12-22）
- **見た目が変わる。** スクリーンショットを撮り直す
- **gpui は 1.0 前で、破壊的変更がある。** フォークの載せ替えは無くなるが、版上げのたびに GUI を直す仕事は残る。gpui-component を使う場合、上げられるのは gpui-component が追随したときだけ
- **依存ツリーにネットワークを扱えるクレートが入る**（`gpui_http_client`。gpui-component を使うなら `smol` も）。**これは認める**（オーナー決定 2026-12-22）。AGENTS.md の禁止事項「ネットワーク通信を行うコードの追加」は WinRemap 自身のコードについての規則として残り、WinRemap のコードからこれらを呼ばない
- **ビルドに Windows SDK の `fxc.exe` が要る**
- **`src/gui/` の約 4,000 行と `theme.rs` を書き直す**

## 却下した代替案

- **egui のまま、フォークを持ち続ける**（ADR 0088 の現状）。費用は最小だが、オーナーの動機に答えない
- **egui のまま、子ビューポートをやめて 1 プロセス 1 ウィンドウにする。** フォークは要らなくなるが、設定とログを同時に開けなくなる（ADR 0035 が退けた形）
- **Slint。** ADR 0030 が却下した理由（GPL-3.0 か帰属表示の義務）は変わっていない
- **gpui を git 依存で使う。** crates.io に版があるので理由が無い

## 承認の記録（2026-12-22）

- **日本語 IME の実打鍵:** オーナーが試作で確かめた（NVIDIA GeForce RTX 3060、Direct3D 11.1、設定ウィンドウは 23 ms で開いた）。未確定文字が入力欄の中に下線付きで出る／変換候補のウィンドウがカーソルの位置に出る／確定・取り消し・再変換ができる、の 3 点とも通った。確かめたのは gpui-component の入力欄であり、gpui だけで入力欄を書く場合は G3 でもう一度確かめる
- **ネットワークを扱えるクレート:** 依存に入ることは気にしない
- **exe の大きさ:** 上限なし
- **gpui-component を使うか:** G3 に入るときに決める
