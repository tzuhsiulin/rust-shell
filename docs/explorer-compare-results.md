# explorer 與 rust-shell 比較結果

量測腳本：`scripts/ci-windows-explorer-compare.ps1`。VM 呼叫：`scripts/vm/Invoke-ExplorerCompare.ps1`。

兩邊量同一組指標。沒跑到的格子寫「未量測」，量測方法有誤的歷史數字標成「無效」。不填估計值。

## 先前 Windows CI 記錄（已標記無效項目）

來源：[CI run 52701620716](https://github.com/tzuhsiulin/rust-shell/actions/runs/52701620716)，commit `2b8a3c7edab614aafb4454b77be7abf3db76f5dd`，`windows-latest`。當時參數為 `-Runs 3 -IdleSeconds 60 -DropWarmup`（去掉暖機後僅 2 筆樣本），rust-shell 以 `--dev` 啟動，explorer 仍是工作階段的 shell。VM `RustShellTest` 尚未跑。

下表保留該次實測記錄，並將量測方法不成立的欄位明確標示為**無效**：

| 指標 | explorer | rust-shell | 有效性與原因 |
| --- | --- | --- | --- |
| 冷啟動到可用工作列 | 無效（原記 21 ms） | 無效（原記 42 ms） | 舊腳本未確認舊工作列已消失且未被 Winlogon 自動重啟（原始樣本 148、14、28 ms 中後兩筆受自動重啟影響）、兩邊啟動參數與重導向方式不同、只等 `FindWindow` 未確認可見與訊息回應，且僅 2 筆有效樣本 |
| 閒置工作集 | 248606720 bytes | 23203840 bytes | 僅代表 `--dev` 並行時的各自行程記憶體，尚非取代 shell 後的比較 |
| 閒置私人位元組 | 91234304 bytes | 4837376 bytes | 同上，`--dev` 下 explorer 仍在執行 |
| 閒置 CPU（60 秒） | 1718 ms | 141 ms | 綁在 `Shell_TrayWnd` 與 `RustShellTaskbar` 所屬行程的 60 秒差值；仍屬 `--dev` 並行狀態 |
| 閒置喚醒次數（60 秒） | 未量測 | 未量測 | 目前沒有可靠的同一量法 |
| 開始功能表開啟延遲 | 無效（原記 71 ms） | 未量測 | 舊腳本對 explorer 只要 `StartMenuExperienceHost` 程序存在且超過 50 ms 就當成已開啟，未檢查視窗實際顯示與未斗篷（uncloaked）；rust-shell 端點擊固定偏移座標未命中開始按鈕，三次皆未開啟 |
| 建立視窗後工作列反應 | 無效（原記 15.5 ms） | 無效（原記 9.5 ms） | 舊腳本只用 `FindWindow` 等待測試視窗本身建立，並未量到工作列實際畫出新視窗按鈕 |
| 檔案視窗開啟 | 無效（原記 4 ms） | 未量測（原記 4 ms 無效） | 舊腳本未排除既有 `CabinetWClass` 視窗且未在每輪後關閉，後續樣本直接命中已開啟視窗；rust-shell 尚未實作自有檔案視窗，當時兩邊其實都啟動原生 `explorer.exe`，在自有檔案視窗完成前應維持未量測 |
| 資料夾列舉 | 無效（原記 5 ms） | 未量測 | 舊腳本量的是 PowerShell `Get-ChildItem`，並非 `explorer.exe` 資料夾檢視列舉 |

## 腳本修正要點

`scripts/ci-windows-explorer-compare.ps1` 已修正下列量測條件：

- **冷啟動**：先請求舊工作列結束並等待視窗與行程完全消失，接著連續監看 1 秒靜止期確認未被自動重啟；兩邊皆以相同 `Start-Process -PassThru`（不附加標準輸出檔案重導向）啟動，量到工作列 `IsWindowVisible`、未斗篷、尺寸已配置且 `SendMessageTimeout(WM_NULL)` 可回應為止，並將預設樣本數提高為 10 次（CI 為 `-Runs 9 -DropWarmup`，取 8 筆樣本）。
- **開始功能表開啟延遲**：explorer 端改檢查 `StartMenuExperienceHost` / `DV2ControlHost` 視窗實際可見、DWM 未斗篷（`DWMWA_CLOAKED == 0`）、尺寸達標且可回應；rust-shell 端依 `taskbar_scene` 與視窗 DPI 精確計算開始按鈕中心座標點擊，並在每輪結束後等待關閉動畫完成。
- **建立視窗後工作列反應**：為測試視窗設定獨立 `AppUserModelID` 避免被合併進既有按鈕，並對工作列按鈕區畫面做像素差異偵測，直到工作列實際繪出新按鈕才停止計時。
- **檔案視窗開啟**：explorer 端先記錄既有 `CabinetWClass` / `ExploreWClass` 清單，只等待新出現、可見且可回應的資料夾視窗，並在每輪結束後關閉；rust-shell 在有自己的檔案視窗前維持未量測。
- **資料夾列舉**：移除 `Get-ChildItem`，改透過 `Shell.Application` 驅動實際開啟的 `CabinetWClass` 視窗導覽至 200 個檔案的資料夾，等待 `explorer.exe` 完成 200 項列舉並更新檢視畫面；若環境無法綁定視窗則記為未量測。

功能要贏過 explorer 的同一指標才算完成，見 [`docs/explorer-parity.md`](explorer-parity.md)。目前沒有任何對照列因此改為 `done`。

在 Windows CI 或測試環境重跑（會重啟 `explorer.exe`，勿在日常實體機直接執行）：

```powershell
cargo build --workspace --release --locked
powershell -File scripts/ci-windows-explorer-compare.ps1 -Runs 10 -DropWarmup -IdleSeconds 60 -OutDir .\test-results\explorer-compare
```

只在 VM `RustShellTest` 跑：

```powershell
.\scripts\vm\Invoke-ExplorerCompare.ps1 -VmName RustShellTest
```
