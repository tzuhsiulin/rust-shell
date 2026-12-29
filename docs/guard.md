# Guard 與退回 Explorer

`rust-shell-guard.exe` 是註冊的 shell。它啟動 `rust-shell.exe`。shell 太快結束，或 120 秒內啟動超過 3 次，guard 會改開 `C:\Windows\explorer.exe`。

## 停用標記

在 `%LOCALAPPDATA%\rust-shell\disable` 放一個檔案，下次登入就直接開 Explorer。刪掉這個檔案後，guard 才會再啟動 rust-shell。

也可以設環境變數 `RUST_SHELL_DISABLE=1`。

## 復原快捷鍵

`Ctrl+Alt+Shift+F12` 會寫入停用標記並啟動 Explorer。這不會改實體機 `HOST-PC` 的 shell，除非那台機器已經把 guard 設成 shell。不要在 `HOST-PC` 上這樣做。

## 記錄

記錄寫在 `%LOCALAPPDATA%\rust-shell\logs\guard.log`。啟動時間寫在 `%LOCALAPPDATA%\rust-shell\guard-starts.txt`，guard 重開後仍計算同一個 120 秒視窗。

## 權限

guard 與 rust-shell 都不應以系統管理員執行。正式 shell 若已提權會拒絕啟動。
