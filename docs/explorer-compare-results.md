# explorer 與 rust-shell 比較結果

量測腳本：`scripts/ci-windows-explorer-compare.ps1`。VM 呼叫：`scripts/vm/Invoke-ExplorerCompare.ps1`。

兩邊量同一組指標。沒跑到的格子寫「未量測」。不填估計值。

## Windows CI 實測

來源：[CI run 52701620716](https://github.com/tzuhsiulin/rust-shell/actions/runs/52701620716)，commit `2b8a3c7edab614aafb4454b77be7abf3db76f5dd`，`windows-latest`。這次閒置取樣綁在 `Shell_TrayWnd` 與 `RustShellTaskbar` 所屬行程。

參數：`-Runs 3 -IdleSeconds 60 -DropWarmup`。中位數取丟掉第一次之後的樣本。rust-shell 以 `--dev` 啟動，當時 explorer 仍是工作階段的 shell。這不是取代 shell 之後的量測。VM `RustShellTest` 尚未跑。

| 指標 | explorer | rust-shell |
| --- | --- | --- |
| 冷啟動到可用工作列 | 21 ms | 42 ms |
| 閒置工作集 | 248606720 bytes | 23203840 bytes |
| 閒置私人位元組 | 91234304 bytes | 4837376 bytes |
| 閒置 CPU（60 秒） | 1718 ms | 141 ms |
| 閒置喚醒次數（60 秒） | 未量測 | 未量測 |
| 開始功能表開啟延遲 | 71 ms | 未量測 |
| 建立視窗後工作列反應 | 15.5 ms | 9.5 ms |
| 檔案視窗開啟 | 4 ms | 4 ms |
| 資料夾列舉 | 5 ms | 未量測 |

原始樣本：

- explorer 冷啟動：148、14、28 ms
- rust-shell 冷啟動：40、45、39 ms
- explorer 開始功能表：93、63、79 ms
- rust-shell 開始功能表：三次都沒等到 `RustShellStart`
- explorer 建立視窗：71、11、20 ms
- rust-shell 建立視窗：8、10、9 ms
- explorer 檔案視窗：4、3、5 ms
- rust-shell 檔案視窗：4、4、4 ms
- explorer 資料夾列舉：7、6、4 ms

說明：

- 冷啟動對 explorer 是重開 `explorer.exe` 後等到 `Shell_TrayWnd`。對 rust-shell 是 `--dev` 啟動後等到 `RustShellTaskbar`。這次 CI 上 rust-shell 冷啟動中位數沒有低於 explorer。
- 閒置取樣 60 秒。腳本記錄這段期間的 CPU 毫秒。喚醒次數目前沒有可靠的同一量法，所以維持未量測。
- 閒置記憶體是各自行程的數字。`--dev` 下 explorer 仍在跑，不能把 rust-shell 行程較小直接當成已取代 shell 之後的結果。
- 檔案視窗對 rust-shell 目前仍是原生 `explorer.exe` 資料夾視窗。這一列的 rust-shell 數字不是自建檔案視窗。
- rust-shell 還沒有自己的資料夾列舉器，這一列對 rust-shell 維持未量測。
- 功能要贏過 explorer 的同一指標才算完成。見 [`docs/explorer-parity.md`](explorer-parity.md)。這次 CI 數字還不能把任何對照列改成 done。

在 Windows 上重跑：

```powershell
cargo build --workspace --release --locked
powershell -File scripts/ci-windows-explorer-compare.ps1 -Runs 5 -IdleSeconds 60 -OutDir .\test-results\explorer-compare
```

只在 VM `RustShellTest` 跑：

```powershell
.\scripts\vm\Invoke-ExplorerCompare.ps1 -VmName RustShellTest
```
