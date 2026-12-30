# rust-shell

用 Rust 與官方 `windows` crate 做的 Windows shell 替代方案。目標是取代登入後的 `explorer.exe`，提供桌面、工作列與開始功能表。

實際把某個帳戶的 shell 換掉，只能在 Hyper-V VM `RustShellTest` 裡做。不要在實體機上更換 shell。

## 這個版本有什麼

- `rust-shell-guard.exe` 是註冊的 shell。它啟動 `rust-shell.exe`，失敗太多次就退回 `C:\Windows\explorer.exe`。
- `rust-shell.exe` 畫底層桌面、AppBar 工作列、開始功能表捷徑、視窗按鈕與時鐘。
- `--dev` 讓工作列跟 Explorer 並存，方便開發。
- 安裝位置是 `C:\Program Files\rust-shell`。

## 建置

需要 Windows 與 Rust 1.85 以上。

```powershell
cargo build --workspace --release --locked
cargo test --workspace --locked
```

開發時可執行：

```powershell
.\target\release\rust-shell.exe --dev
```

## 文件

- [擁有者準備事項](docs/owner-setup.md)
- [Guard 與退回 Explorer](docs/guard.md)
- [VM 測試](docs/vm-testing.md)
- [設計方向](docs/design.md)
- [WinRust 議題對照](docs/winrust-lessons.md)
- [研究報告](docs/research/winrust-critique-and-ui.md)
- [提交與合併訊息](docs/commit-hygiene.md)

## 已知風險

目前建置沒有程式碼簽章。Defender 可能誤判。正式發布前要簽章。

## 授權

本專案以 GNU 通用公共授權條款第 3 版（僅限第 3 版，GPL-3.0-only）釋出，全文請見 [LICENSE](LICENSE)。
