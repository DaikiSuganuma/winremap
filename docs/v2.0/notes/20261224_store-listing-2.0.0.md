# Microsoft Store 掲載情報の差分（v2.0.0）

- 作成日: 2026-12-24
- 作成: Claude Code（AI モデル: claude-opus-5-6）／提出はオーナー
- 元資料: [v0.6.0 の掲載情報草案](../../v0.6/notes/20260729_store-listing.md)、[v1.0.1 の差分ノート](../../v1.0.1/notes/20260914_store-listing-1.0.1.md)、[リリース手順 §4.2](../../03_release-operations.md)
- 関連: [ADR 0089](../decisions/0089-gui-framework-gpui.md)、[リリースノート](20261223_release-notes-2.0.0.md)

## 0. 書き換える欄

| 欄 | 扱い |
|---|---|
| **このバージョンの新機能** | **書き換える**（§1） |
| **説明**（日・英） | **1 文だけ書き換える**（§2） |
| **`runFullTrust` の理由説明** | **1 文だけ書き換える**（§3）。欄が出たとき |
| スクリーンショット | egui 版の窓のまま。撮り直したら差し替える（このまま提出もできるが、見た目が実物と違う） |
| 主な機能・短い説明・検索キーワード | 変更なし（「ネットワーク通信なし」は動作についての文で、正しいまま） |

説明を変える理由: 「ネットワーク通信を行うコードがそもそも含まれていません」は、gpui の依存に通信できるライブラリが入った 2.0 では字義どおりには正しくない。プライバシーページと README は同じ理由で直してある（オーナー承認 2026-12-23）。

## 1. このバージョンの新機能

### 日本語

> 設定ウィンドウとログウィンドウを作り直した版です。キーの置き換えと設定ファイルの書き方は変わりません。いまの設定をそのまま使えます。
>
> ・設定ウィンドウとログウィンドウの見た目が変わりました。できることは同じです
> ・拡大表示の画面で、ウィンドウの文字がくっきりします
> ・ウィンドウを開いているとき、閉じたあとに使うメモリが減りました
> ・ログウィンドウの「最新に追従」を入れ直すと、すぐに最新の行へ移ります
>
> 既知の問題: delay_ms を設定しているときは、記憶したマクロの再生が終わるまで Ctrl・Alt・Shift・Win を押さないでください。残りの文字と組み合わさって届くことがあります。

### English

> The settings window and the log window have been rebuilt. Remapping and the config file format are unchanged, and your current config works as it is.
>
> - The settings and log windows look different; they do the same things
> - Text in the windows is sharp on a scaled display
> - The windows use less memory, both while open and after you close them
> - Ticking "Follow newest" in the log window again jumps to the newest line at once
>
> Known issue: with delay_ms set, do not press Ctrl, Alt, Shift or Win until a recorded macro has finished replaying. The keys still to come can arrive combined with the one you are holding.

## 2. 説明の 1 文

| | 今の文 | 差し替え |
|---|---|---|
| 日本語 | ネットワーク通信を行うコードがそもそも含まれていません。 | ネットワーク通信は一切行いません。 |
| English | There is no networking code in the program at all. | It makes no network connections at all. |

## 3. `runFullTrust` の理由説明の 1 文

- 今: `and it contains no networking code of any kind — no telemetry, no auto-update.`
- 差し替え: `and it makes no network connections of any kind — no telemetry, no auto-update.`

## 4. 提出するパッケージ

Release の公開（2026-12-23 21:26:01 UTC）のあと、`v2.0.0` と差分の無い作業ツリーから `build.ps1 -Pack` で作った。

| 見るもの | 結果 |
|---|---|
| ファイル | `packaging\msix\out\winremap-2.0.0.msix`、9,568,320 バイト |
| SHA256 | `490996d01e39854ccca9318b5e81b2bfa0989a3500492b8c3054c5c95d47a0cc` |
| `AppxSignature.p7x` | 入っていない（Store が再署名する） |
| Identity | `SUGANUMADaiki.WinRemap`・`2.0.0.0`・`CN=38CDEE8D-0FAC-4CBA-A3DA-17BBDD107F55`・`x64` |
| `PublisherDisplayName` | `SUGANUMA Daiki` |
| 中の `winremap.exe` | 26,401,280 バイト（Release のものは CI でのビルドで 26,373,120 バイト。ソースは同じタグ） |
| `resources.pri` | 3,664 バイト。エントリ数 39 は 1.0.1 と同じ |
| `privacy.html` | 日英とも 200 |

## 5. P-9（Store 版の更新）を測るための仕込み

オーナーの機械には Store 版 1.0.1 が入っている。**1.0.1 → 2.0.0 の更新は 1 度しか測れない。** 認定が通ると自動で更新されうるので、**提出の前後に**済ませておく。

1. 設定 → アプリ → スタートアップで WinRemap を**オン**にする（保たれるかを見るため）
2. 今使っている設定ファイルの名前を控える
3. 認定の連絡が来たら、更新されたあとに、版が 2.0.0・同じ設定ファイル・自動起動がオンのままかを見る

**2026-12-24、オーナーが Partner Center へ提出したと連絡があった。認定待ち。**
