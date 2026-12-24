# v2.1.0 リリースノート（ドラフト本文）

- 作成日: 2026-12-24
- 作成: Claude Code（AI モデル: claude-opus-5-6）／公開: Claude Code（オーナーの指示 2026-12-24）
- 用途: [リリース手順 §2 手順 6](../../03_release-operations.md) — `gh release edit v2.1.0 --notes-file <このファイルの本文部分>`
- 体裁は [v1.0.1 のノート](../../v1.0.1/notes/20260914_release-notes-1.0.1.md)に合わせた（日本語 → `---` → 英語）
- 根拠: [ADR 0099](../decisions/0099-replay-asks-the-keyboard.md)、[開発計画 §4 X](../01_development-plan.md)、[CHANGELOG 2.1.0](../../../CHANGELOG.md)、[受け入れの記録](../03_acceptance-checklist.md)

---

## WinRemap v2.1.0 — マクロの再生と設定ウィンドウの不具合を直しました

不具合の修正が中心の版です。**設定ファイルの書き方は変わりません。** いまの設定ファイルをそのまま使えます。

### 修正

- **マクロの再生中に Ctrl・Alt・Shift・Win を押しても、入力される内容が変わらなくなりました**
  `[macro]` の `delay_ms` を設定していると、残りの文字が押したキーと組み合わさり、「すべて選択」などになることがありました。再生中に離した修飾キーが、押されたまま残ることがある問題も直しました。2.0.0 の「既知の問題」に書いていたものです。
- **「前面アプリを取り込む」が、頼んだキーマップに入るようになりました**
  3 秒の待ち時間の間にキーマップを並べ替えたり削除したりすると、別のキーマップに入ることがありました。
- **記号キーの表記を揃えました**
  設定ウィンドウの出力やマクロのバナーで `C-Oem1` のように出ていたものが、入力と同じ `C-;` の形になります。設定ファイルでは、これまでどおりどちらの書き方も使えます。
- **マクロの待ち時間と記憶キーの両方に誤りがあるとき、両方を一度に知らせます**
- **`--help` が勧める `--macro-delay` の値を、README と同じにしました**
- **設定の再読み込みで、マクロの記憶と IME の表示が動き出さないことがある問題を直しました**

### 既知の問題

- **現在の Windows のメモ帳は、続けて送られた文字を取りこぼすことがあります。** `[macro]` の `delay_ms` を `15` にすると、確認した範囲では抜けませんでした。

### インストール

- **Microsoft Store**: https://apps.microsoft.com/detail/9N6TQDXRX5WV （警告なし・自動更新。GitHub より遅れて届きます）
- **winget**: `winget install DaikiSuganuma.WinRemap`（2.1.0 のマニフェストは公開後に提出します。それまでは以前の版が入ります）
- インストーラー: `winremap-setup.exe`（管理者権限不要・ユーザー単位）
- ポータブル: `winremap.exe`（1 ファイル。設定は `%APPDATA%\winremap\config.toml`）

`SmartScreen`（「Windows によって PC が保護されました」）は**GitHub から落としたファイル**に出ます。署名なしのためです。**詳細情報 → 実行**で起動できます。下記の検証を推奨します。Store 版ではこの警告自体が出ません。

### ダウンロードの検証

    (Get-FileHash .\winremap-setup.exe -Algorithm SHA256).Hash.ToLower()   # SHA256SUMS と照合
    gh attestation verify .\winremap-setup.exe --repo DaikiSuganuma/winremap

公式の配布経路は **Microsoft Store・winget・GitHub Releases の 3 つ**です。それ以外で配布されているバイナリは非公式です。

**Full changelog:** https://github.com/DaikiSuganuma/winremap/blob/v2.1.0/CHANGELOG.md

---

## WinRemap v2.1.0 — fixes for macro replay and the settings window

This version is mostly bug fixes. **The config file format is unchanged.** Your config file works as it is.

### Fixed

- **Pressing Ctrl, Alt, Shift or Win while a recorded macro replays no longer changes what it types**
  With `delay_ms` set under `[macro]`, the keys still to come could combine with the one you pressed and turn into a shortcut such as Select All. A modifier you let go of during a replay could also stay stuck down. This was the known issue listed for 2.0.0.
- **"Capture the foreground app" puts the app on the keymap that asked for it**
  Moving or deleting a keymap during the three-second countdown could put it on another one.
- **Symbol keys are spelled the same way everywhere**
  Outputs in the settings window and the macro banner showed `C-Oem1`; they now say `C-;`, like the inputs. Both spellings still work in the config file.
- **A config file that gets both the macro delay and the recording keys wrong is told about both at once**
- **`--help` recommends the same `--macro-delay` values as the README**
- **Macro recording and the IME indicator could fail to start again after a config reload**

### Known issues

- **The current Windows Notepad can drop keys that are sent in quick succession.** Setting `delay_ms` to `15` under `[macro]` avoided it in our testing.

### Install

- **Microsoft Store**: https://apps.microsoft.com/detail/9N6TQDXRX5WV (no warning, auto-updates; new versions arrive later than on GitHub)
- **winget**: `winget install DaikiSuganuma.WinRemap` (the 2.1.0 manifest is submitted after this release is published; until then you get an earlier version)
- Installer: `winremap-setup.exe` (per-user, no admin rights)
- Portable: `winremap.exe` (single file; config at `%APPDATA%\winremap\config.toml`)

SmartScreen ("Windows protected your PC") appears for **files downloaded from GitHub**, because they are unsigned. Choose **More info → Run**. Verifying your download is recommended; the Store build does not raise the warning at all.

### Verify your download

    (Get-FileHash .\winremap-setup.exe -Algorithm SHA256).Hash.ToLower()   # compare with SHA256SUMS
    gh attestation verify .\winremap-setup.exe --repo DaikiSuganuma/winremap

The official channels are **Microsoft Store, winget and GitHub Releases**. Binaries distributed anywhere else are unofficial.

**Full changelog:** https://github.com/DaikiSuganuma/winremap/blob/v2.1.0/CHANGELOG.md
