# VM 測試

只對 Hyper-V VM `RustShellTest` 執行。腳本若發現目標不是這台 VM，或來賓電腦名稱不是 `RustShellTest`，會直接拒絕。未驗證的機器一律不當成安全目標。

實體機名稱不要寫進 git。把受保護的電腦名稱寫在未追蹤的 `scripts/vm/local.protected-hosts.txt`（可從 `scripts/vm/local.protected-hosts.txt.example` 複製），或設環境變數 `RUSTSHELL_PROTECTED_HOSTS`。兩者都沒設時，任何會更換 shell 的步驟仍必須先確認目標是 Hyper-V 來賓，且來賓電腦名稱是 `RustShellTest`。

## 執行

在已重新登入、且具有 Hyper-V 權限的實體機上：

```powershell
cargo build --workspace --release --locked
.\scripts\vm\Invoke-RustShellVmTest.ps1 -VmName RustShellTest
```

腳本會做這些事：

1. 用 PowerShell Direct 把 `rust-shell.exe` 與 `rust-shell-guard.exe` 複製到 VM 的 `C:\Program Files\rust-shell`。
2. 只把 `shelltest` 的 Winlogon Shell 設成 guard。
3. 重開 VM 並等待。
4. 檢查 `rust-shell` 與 `rust-shell-guard` 在執行、`explorer` 不是 shell、mutex 狀態、guard 記錄、事件 1000/1001，以及 Windows Search 沒有被停用。
5. 用 `Msvm_VirtualSystemManagementService.GetVirtualSystemThumbnailImage` 截圖。
6. 把報告寫到 `test-results/<timestamp>/`。
7. 還原檢查點 `clean-baseline`。

## 手動檢查

自動腳本還不能代替這些項目：

- 注音候選字視窗
- 微軟拼音候選字視窗
- 最大化視窗是否停在工作列上方
- Win+Tab
- 開啟設定

這些步驟寫在 `.cursor/skills/verify-rust-shell/SKILL.md`。

## explorer 比較量測

只在 VM `RustShellTest` 跑。腳本會把比較程式複製進客體，對 explorer 與 rust-shell 量同一組指標。沒跑到的列標未量測。

```powershell
cargo build --workspace --release --locked
.\scripts\vm\Invoke-ExplorerCompare.ps1 -VmName RustShellTest
```

結果寫在 `test-results/compare-<timestamp>/`。不要在實體機更換 shell。
