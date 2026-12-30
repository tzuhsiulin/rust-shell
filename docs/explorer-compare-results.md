# explorer 與 rust-shell 比較結果

量測腳本：`scripts/ci-windows-explorer-compare.ps1`。VM 呼叫：`scripts/vm/Invoke-ExplorerCompare.ps1`。

兩邊量同一組指標。沒跑到的格子寫「未量測」。不填估計值。

這份表在雲端 Linux 環境寫下。該環境沒有 Windows、沒有 explorer，也沒有 `RustShellTest`。Windows CI 或 VM 跑完之前，全部維持未量測。

| 指標 | explorer | rust-shell |
| --- | --- | --- |
| 冷啟動到可用工作列 | 未量測 | 未量測 |
| 閒置工作集 | 未量測 | 未量測 |
| 閒置私人位元組 | 未量測 | 未量測 |
| 閒置 CPU（60 秒） | 未量測 | 未量測 |
| 閒置喚醒次數（60 秒） | 未量測 | 未量測 |
| 開始功能表開啟延遲 | 未量測 | 未量測 |
| 建立視窗後工作列反應 | 未量測 | 未量測 |
| 檔案視窗開啟 | 未量測 | 未量測 |
| 資料夾列舉 | 未量測 | 未量測 |

說明：

- 冷啟動對 explorer 是重開 `explorer.exe` 後等到 `Shell_TrayWnd`。對 rust-shell 是 `--dev` 啟動後等到 `RustShellTaskbar`。
- 閒置取樣預設 60 秒。腳本記錄這段期間的 CPU 毫秒。喚醒次數目前沒有可靠的同一量法，所以維持未量測。
- 檔案視窗對 rust-shell 目前仍是原生 `explorer.exe` 資料夾視窗。
- rust-shell 還沒有自己的資料夾列舉器，這一列對 rust-shell 維持未量測。
- 功能要贏過 explorer 的同一指標才算完成。見 [`docs/explorer-parity.md`](explorer-parity.md)。

在 Windows 上重跑：

```powershell
cargo build --workspace --release --locked
powershell -File scripts/ci-windows-explorer-compare.ps1 -Runs 5 -IdleSeconds 60 -OutDir .\test-results\explorer-compare
```

只在 VM `RustShellTest` 跑：

```powershell
.\scripts\vm\Invoke-ExplorerCompare.ps1 -VmName RustShellTest
```
