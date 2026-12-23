# v2.0.0 リリースノート（ドラフト本文）

- 作成日: 2026-12-23
- 作成: Claude Code（AI モデル: claude-opus-5-6）／公開: オーナー
- 用途: [リリース手順 §2 手順 6](../../03_release-operations.md) — `gh release edit v2.0.0 --notes-file <このファイルの本文部分>`
- 体裁は [v1.0.1 のノート](../../v1.0.1/notes/20260914_release-notes-1.0.1.md)に合わせた（日本語 → `---` → 英語）
- 根拠: [ADR 0089](../decisions/0089-gui-framework-gpui.md)・[0091](../decisions/0091-overlay-threads-stay-dpi-unaware.md)・[0094](../decisions/0094-remove-egui.md)、[CHANGELOG 2.0.0](../../../CHANGELOG.md)、[受け入れの記録](../03_acceptance-checklist.md)

---

## WinRemap v2.0.0 — 設定とログのウィンドウを作り直しました

設定ウィンドウとログウィンドウを描く仕組み（GUI ツールキット）を、egui から gpui に入れ替えた版です。**キーの置き換え、設定ファイルの書き方、コマンドラインは変わりません。** いまの設定ファイルをそのまま使えます。

### 変わったこと

- **設定ウィンドウとログウィンドウの見た目が変わりました**
  表示する内容とできることは同じです。Windows のライト／ダークには、これまでどおり合わせます。
- **拡大表示の画面で、ウィンドウの文字がくっきりします**
  これまでは Windows が引き伸ばして表示していました。IME の表示とマクロ記憶のバナーの大きさは変わりません。
- **ログウィンドウの「最新に追従」を入れ直すと、すぐに最新の行へ移ります**
  これまでは、自分で一番下まで送る必要がありました。
- **実行ファイルが大きくなりました**
  約 10 MB から約 26 MB になりました。新しいツールキットが、GPU での描画と文字の表示の仕組みを持っているためです。
- **使うメモリが減りました**
  設定とログの両方を開いた状態で約 90 MB から約 31 MB に、閉じたあとは約 69 MB から約 10 MB になりました（仮想マシンでの測定）。
- **ネットワークについて**
  新しいツールキットの依存に、ネットワークを扱えるライブラリが含まれます。WinRemap はそれを呼び出さず、これまでどおり通信を行いません。詳しくは[プライバシーポリシー](https://daikisuganuma.github.io/winremap/ja/privacy.html)をご覧ください。

### 既知の問題

- **`delay_ms` を設定しているとき、記憶したマクロの再生が終わるまで Ctrl・Alt・Shift・Win を押さないでください**（最大 0.3 秒）。残りの文字が、押しているキーと組み合わさって届きます。「すべて選択」になり、続く操作で文章が消えることがあります。この版で新しく起きるようになったものではありません。次の版で直す予定です。
- **現在の Windows のメモ帳は、続けて送られた文字を取りこぼすことがあります。** `[macro]` の `delay_ms` を `15` にすると、確認した範囲では抜けませんでした。

### インストール

- **Microsoft Store**: https://apps.microsoft.com/detail/9N6TQDXRX5WV （警告なし・自動更新。2.0.0 は審査を通ったあとに届きます）
- **winget**: `winget install DaikiSuganuma.WinRemap`（2.0.0 のマニフェストは公開後に提出します。それまでは以前の版が入ります）
- インストーラー: `winremap-setup.exe`（管理者権限不要・ユーザー単位）
- ポータブル: `winremap.exe`（1 ファイル。設定は `%APPDATA%\winremap\config.toml`）

`SmartScreen`（「Windows によって PC が保護されました」）は**GitHub から落としたファイル**に出ます。署名なしのためです。**詳細情報 → 実行**で起動できます。下記の検証を推奨します。Store 版ではこの警告自体が出ません。

### ダウンロードの検証

    (Get-FileHash .\winremap-setup.exe -Algorithm SHA256).Hash.ToLower()   # SHA256SUMS と照合
    gh attestation verify .\winremap-setup.exe --repo DaikiSuganuma/winremap

公式の配布経路は **Microsoft Store・winget・GitHub Releases の 3 つ**です。それ以外で配布されているバイナリは非公式です。

**Full changelog:** https://github.com/DaikiSuganuma/winremap/blob/v2.0.0/CHANGELOG.md

---

## WinRemap v2.0.0 — the settings and log windows, rebuilt

This version replaces the GUI toolkit that draws the settings window and the log window: gpui instead of egui. **Remapping, the config file format and the command line are unchanged.** Your config file works as it is.

### Changed

- **The settings and log windows look different**
  They show the same things and do the same things, and they still follow Windows' light and dark modes.
- **Text in the windows is sharp on a scaled display**
  Windows used to stretch them. The IME indicator and the macro-recording banner keep their size.
- **Ticking the log window's follow box again jumps to the newest line at once**
  You used to have to scroll to the bottom yourself.
- **The executable is larger**
  About 26 MB, up from about 10 MB: the new toolkit carries its own GPU renderer and text stack.
- **The windows use less memory**
  About 31 MB with both open, down from about 90 MB, and about 10 MB once closed again, down from about 69 MB (measured in a virtual machine).
- **About the network**
  The new toolkit's dependencies include libraries that can use the network. WinRemap never calls them and, as before, makes no network connection. See the [privacy policy](https://daikisuganuma.github.io/winremap/privacy.html).

### Known issues

- **With `delay_ms` set, do not press Ctrl, Alt, Shift or Win until a recorded macro has finished replaying** (at most 0.3 seconds). The keys still to come arrive combined with the one you are holding. That can turn into Select All, and the next keystroke can then delete your text. This is not new in 2.0.0; a fix is planned for the next version.
- **The current Windows Notepad can drop keys that are sent in quick succession.** Setting `delay_ms` to `15` under `[macro]` avoided it in our testing.

### Install

- **Microsoft Store**: https://apps.microsoft.com/detail/9N6TQDXRX5WV (no warning, auto-updates; 2.0.0 arrives once it passes certification)
- **winget**: `winget install DaikiSuganuma.WinRemap` (the 2.0.0 manifest is submitted after this release is published; until then you get an earlier version)
- Installer: `winremap-setup.exe` (per-user, no admin rights)
- Portable: `winremap.exe` (single file; config at `%APPDATA%\winremap\config.toml`)

SmartScreen ("Windows protected your PC") appears for **files downloaded from GitHub**, because they are unsigned. Choose **More info → Run**. Verifying your download is recommended; the Store build does not raise the warning at all.

### Verify your download

    (Get-FileHash .\winremap-setup.exe -Algorithm SHA256).Hash.ToLower()   # compare with SHA256SUMS
    gh attestation verify .\winremap-setup.exe --repo DaikiSuganuma/winremap

The official channels are **Microsoft Store, winget and GitHub Releases**. Binaries distributed anywhere else are unofficial.

**Full changelog:** https://github.com/DaikiSuganuma/winremap/blob/v2.0.0/CHANGELOG.md
