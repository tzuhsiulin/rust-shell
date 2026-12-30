# WinRust 議題對照清單

這份清單把 WinRust 的相關 issue 對到 rust-shell 的設計決定，以及用來證明我們沒有重蹈覆轍的測試或 VM 檢查。

來源：

- 研究報告 [`docs/research/winrust-critique-and-ui.md`](research/winrust-critique-and-ui.md)
- 離線 dump：`all.json` 含 4601 筆 issues+PR，其中 issue 1951 筆。標籤掃描結果是 `bug` 427 筆，沒有 `crash` 或 `regression` 標籤。原始 dump 不進 git。
- 沒有 `bug` 標籤、但與 shell 直接相關的舊 issue 也列入，例如 #294、#299、#338、#257、#275、#425。

每個 PR 都要寫出它碰到的清單編號。VM 驗證技能會跑適用的檢查。雲端環境跑不了 Hyper-V，所以 VM 證明在第一次於 `RustShellTest` 執行前都還是 pending。

狀態欄：

- `host`：主機單元測試或靜態檢查
- `vm`：只在 VM `RustShellTest` 跑
- `pending-vm`：腳本已寫好，尚未在 VM 取得輸出

## 必列項目

| Issue | WinRust 問題 | 我們的設計決定 | 證明方式 | 狀態 |
| --- | --- | --- | --- | --- |
| [#4162](https://github.com/HuhDept/WinRust/issues/4162) | 登入交接把啟動慢的 bar 當成已死，Explorer 沒停，出現雙桌面 | guard 用子程序 handle 與 `Local\rust-shell-single` mutex 判斷存活，不看視窗在不在。慢啟動只要程序還在就算活著 | `cargo test -p rust-shell-core` 的 `liveness` 測試。VM 腳本檢查 `rust-shell`、guard、mutex，並確認 `explorer` 不是 shell | host 通過。vm pending |
| [#1120](https://github.com/HuhDept/WinRust/issues/1120) | 取代 Explorer 後微軟拼音候選字視窗不出現 | 桌面不設 topmost、不設 layered。工作列與開始功能表不使用會蓋住 IME 的樣式。不呼叫 `ImmDisableIME` | VM 內分別切到注音與微軟拼音，輸入後截圖確認候選字視窗 | pending-vm |
| [#4605](https://github.com/HuhDept/WinRust/issues/4605) | 混合 DPI 時桌面用到副螢幕 DPI，圖示排列錯亂 | 程序啟動就設 Per-Monitor V2。每個視窗用自己的 `GetDpiForWindow` 換算 | `layout` 單元測試。VM 若只有單螢幕，先記錄 DPI。混合 DPI 要另接第二螢幕後再測 | host 通過。vm pending |
| [#4059](https://github.com/HuhDept/WinRust/issues/4059) | 工作區彈回全螢幕，最大化視窗被 bar 蓋住 | 工作列用 `SHAppBarMessage` 註冊 AppBar，並在重新整理時重設位置 | VM 開啟記事本並最大化，截圖確認視窗底邊停在工作列上方 | pending-vm |
| [#1232](https://github.com/HuhDept/WinRust/issues/1232) | 與 Wallpaper Engine 爭奪 WorkerW，桌面閃爍重啟 | MVP 桌面是自己的底層視窗，不建立第二個 `Progman`，也不搶 WorkerW | VM 截圖確認只有一個桌面。之後若做桌面圖示，再加 WorkerW 檢查 | pending-vm |
| [#3770](https://github.com/HuhDept/WinRust/issues/3770) | 程式當掉後按 Win 鍵，舊的開始功能表也跳出來 | MVP 不掛 `WH_KEYBOARD_LL`，也不攔截 Win 鍵。開始功能表只由我們的開始按鈕打開 | VM 按 Win 鍵，截圖確認沒有同時出現兩套開始功能表。Win+Tab 也要能用 | pending-vm |
| [#2094](https://github.com/HuhDept/WinRust/issues/2094) | 開始功能表 hover 時 GDI 重繪造成高 CPU | 開始功能表只在 `WM_PAINT` 重畫。hover 動畫之後走 Composition，並受 reduced-motion 控制 | VM 打開開始功能表後看工作管理員 CPU。完整 hover 路徑仍是 stub | pending-vm |
| [#4025](https://github.com/HuhDept/WinRust/issues/4025) | topbar 反覆喚醒獨立顯示卡，滑鼠週期卡住 | guard 用 `Wait` 等子程序結束，不用每秒 sleep 輪詢視窗。效果可關 | 程式碼審查與 guard 記錄。VM 閒置後看 guard.log 沒有重啟風暴 | host 部分完成。vm pending |
| [#3852](https://github.com/HuhDept/WinRust/issues/3852) | Defender 把未簽章的 WinRust.exe 當木馬隔離 | 安裝到 Program Files。文件寫明未簽章是已知風險。正式發布前要簽章 | VM 複製後確認 Defender 沒有隔離。簽章計畫見下方 | pending-vm |

## 掃描後補上的相關項目

| Issue | WinRust 問題 | 我們的設計決定 | 證明方式 | 狀態 |
| --- | --- | --- | --- | --- |
| [#1134](https://github.com/HuhDept/WinRust/issues/1134) | 中文輸入看不到候選詞 | 與 #1120 同一組 IME 規則 | 與 #1120 同一輪 VM 輸入檢查 | pending-vm |
| [#1744](https://github.com/HuhDept/WinRust/issues/1744) | 開始功能表搜尋框無法輸入 | 開始功能表用可取得焦點的 `EDIT` 子視窗做搜尋，方向鍵在清單與電源動作間移動 | `start_menu` 搜尋與焦點測試。VM 打開開始功能表後輸入注音或英文 | host 通過。vm pending |
| [#3860](https://github.com/HuhDept/WinRust/issues/3860) | 開始功能表圖示要好幾秒才出現 | 先畫名稱與字母徽章。`SHGetFileInfo` 在背景執行緒抓圖示，快取後再重畫 | Windows CI 對已知捷徑抽出非空圖示點陣。VM 打開開始功能表，名稱應立即出現，圖示隨後補上 | host 通過。vm pending |
| [#3893](https://github.com/HuhDept/WinRust/issues/3893) | rs-shell 用 sleep 輪詢 | guard 以 `Child::wait` 等待程序結束。工作列用 `RegisterShellHookWindow` 與 `SetWinEventHook` 重建清單，時鐘用 30 秒 timer，不再每秒重掃視窗 | `shell_events` 單元測試。閱讀 `crates/rust-shell/src/taskbar.rs` | host |
| [#4237](https://github.com/HuhDept/WinRust/issues/4237) | 閒置後桌面變黑 | 桌面視窗保持可見並畫不透明內容層 | VM 登入後截圖，確認不是黑畫面 | pending-vm |
| [#4604](https://github.com/HuhDept/WinRust/issues/4604) | Win+D 失效且桌面變黑 | 不攔截 Win+D。桌面在最底層 | VM 按 Win+D 後截圖 | pending-vm |
| [#4000](https://github.com/HuhDept/WinRust/issues/4000) | 桌面變黑 | 同 #4237 | 同 #4237 | pending-vm |
| [#4538](https://github.com/HuhDept/WinRust/issues/4538) | 換成 WinRust shell 後動態桌布失效 | 不建立第二個 Progman，不搶 WorkerW | 與 #1232 同一張桌面截圖 | pending-vm |
| [#4464](https://github.com/HuhDept/WinRust/issues/4464) | 多螢幕工作列不同步 | 工作列先做主螢幕 AppBar。多螢幕列在後續工作 | 單螢幕 VM 先確認主螢幕工作列。多螢幕另測 | pending-vm |
| [#1171](https://github.com/HuhDept/WinRust/issues/1171) | 無法指定工作列顯示在哪一個螢幕 | 同 #4464 | 同 #4464 | pending-vm |
| [#4163](https://github.com/HuhDept/WinRust/issues/4163) | 切換顯示器後圖示標籤縮放不一致 | 每個視窗用自己的 DPI。MVP 不做桌面圖示 | `layout` 測試。桌面圖示不在 MVP | host |
| [#3945](https://github.com/HuhDept/WinRust/issues/3945) | 兩個螢幕縮放不同時視窗尺寸錯誤 | 工作列在 `GetDpiForWindow` 後重算高度 | VM 截圖核對工作列高度 | pending-vm |
| [#4561](https://github.com/HuhDept/WinRust/issues/4561) | Windows Search 異常，最大化貼齊出錯 | 不停用 Search。最大化交給系統與 AppBar 工作區 | VM 確認 WSearch 仍在。最大化檢查同 #4059 | pending-vm |
| [#299](https://github.com/HuhDept/WinRust/issues/299) | 安裝失敗後 Windows Search 一直停用 | 不安裝搜尋取代，不改 Search 服務 | VM 腳本若看到 WSearch 停止就失敗 | pending-vm |
| [#338](https://github.com/HuhDept/WinRust/issues/338) | 移除服務後解析度與右鍵失效 | 不調整系統服務 | 程式碼與安裝腳本都不碰服務 | host |
| [#1011](https://github.com/HuhDept/WinRust/issues/1011) | 希望保留 Windows 內建搜尋 | 保留 Search | 同 #299 | pending-vm |
| [#3515](https://github.com/HuhDept/WinRust/issues/3515) | 更新後權限與 UAC 副作用 | shell 與 guard 都不提權執行。啟動時若已提權就拒絕 | `refuse_if_elevated`。VM 以一般權限的 shelltest 登入 | pending-vm |
| [#3672](https://github.com/HuhDept/WinRust/issues/3672) | 使用 XignCode 的遊戲無法啟動 | 不用 IFEO 重新導向系統程式 | 程式碼沒有 IFEO 寫入 | host |
| [#898](https://github.com/HuhDept/WinRust/issues/898) | Run as admin 相關問題 | 與 #3515 相同，shell 保持一般權限 | 同 #3515 | pending-vm |
| [#819](https://github.com/HuhDept/WinRust/issues/819) | Win 鍵與快捷鍵偶發失效 | MVP 不裝低階鍵盤 hook | VM 確認 Win 鍵仍交給系統 | pending-vm |
| [#3783](https://github.com/HuhDept/WinRust/issues/3783) | 缺少 Win+Tab 等 shell 問題 | 不攔截 Win+Tab | VM 按 Win+Tab 後截圖 | pending-vm |
| [#294](https://github.com/HuhDept/WinRust/issues/294) | Win+Tab 無法切換虛擬桌面 | 同 #3783 | 同 #3783 | pending-vm |
| [#1044](https://github.com/HuhDept/WinRust/issues/1044) | 設定打不開 | Explorer 不是 shell 時啟動 `ShellAppRuntime.exe`，並使用一般使用者權杖 | VM 開啟設定。Store 應用要能出現 | pending-vm |
| [#1394](https://github.com/HuhDept/WinRust/issues/1394) | 需要可恢復的 Explorer 退回路徑 | guard 在超過重啟門檻、看到 disable 標記或按下 Ctrl+Alt+Shift+F12 時啟動 `C:\Windows\explorer.exe` | `crash` 單元測試。VM 可在測試結束後還原 checkpoint | host 通過。vm pending |
| [#4396](https://github.com/HuhDept/WinRust/issues/4396) | 下載被 Windows 標成病毒 | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#4609](https://github.com/HuhDept/WinRust/issues/4609) | 再次被標成 Wacatac | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#4001](https://github.com/HuhDept/WinRust/issues/4001) | 0.9 版被判病毒 | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#4218](https://github.com/HuhDept/WinRust/issues/4218) | VirusTotal 報成木馬 | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#4385](https://github.com/HuhDept/WinRust/issues/4385) | 雙擊 7z 叫出原生 explorer | MVP 保留原生 Explorer 資料夾視窗，不重新導向資料夾開啟命令 | VM 從開始功能表選「開啟檔案總管」，應出現原生資料夾視窗，且 shell 仍是 rust-shell | pending-vm |
| [#257](https://github.com/HuhDept/WinRust/issues/257) | 不顯示候選詞 | 與 #1120 同一組 IME 規則 | 與 #1120 同一輪 VM 輸入檢查 | pending-vm |
| [#275](https://github.com/HuhDept/WinRust/issues/275) | Defender 判成 Trojan | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#425](https://github.com/HuhDept/WinRust/issues/425) | Kaspersky 判成惡意程式 | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#2644](https://github.com/HuhDept/WinRust/issues/2644) | Updater 被標成 Wacatac | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#2422](https://github.com/HuhDept/WinRust/issues/2422) | Trojan detection | 與 #3852 同一簽章計畫 | 同 #3852 | pending-vm |
| [#1337](https://github.com/HuhDept/WinRust/issues/1337) | 輸入法重試打到別的前景視窗 | shell 不重送 IME 按鍵，也不搶前景 | VM 在記事本輸入注音，候選字應跟著記事本 | pending-vm |
| [#1914](https://github.com/HuhDept/WinRust/issues/1914) | 輸入法狀態視窗跳到畫面中央 | 不重定位其他程序的 IME 視窗 | 與 #1120 同一輪截圖 | pending-vm |
| [#1296](https://github.com/HuhDept/WinRust/issues/1296) | overlay 在 Run 尚未跑完就結束 Explorer | guard 是登入 shell，不走 overlay 交接，也不提前殺 Explorer | VM 登入後確認沒有雙桌面，且 `explorer` 不是 shell | pending-vm |
| [#1424](https://github.com/HuhDept/WinRust/issues/1424) | 取代工作列後 Win+Tab 失效 | 不攔截 Win+Tab | 與 #294 同一輪 VM 檢查 | pending-vm |
| [#2326](https://github.com/HuhDept/WinRust/issues/2326) | 混合 DPI 副螢幕工作列問題 | 每個視窗用自己的 DPI | 與 #4605 同一組 DPI 檢查 | host |
| [#2950](https://github.com/HuhDept/WinRust/issues/2950) | 工作列卡在視窗下面 | AppBar 維持 topmost，並重設工作區 | 與 #4059 同一輪最大化檢查 | pending-vm |
| [#3559](https://github.com/HuhDept/WinRust/issues/3559) | Explorer 不是 shell 時 openwith 對話框不出現 | 啟動 `ShellAppRuntime.exe` | VM 對未知副檔名選「選擇應用程式」 | pending-vm |
| [#38](https://github.com/HuhDept/WinRust/issues/38) | 應用程式選擇對話框跑出螢幕 | 不改系統對話框位置。之後若要拉回，只用公開的 `SetWinEventHook` | VM 打開選擇應用程式對話框並截圖 | pending-vm |
| [#1071](https://github.com/HuhDept/WinRust/issues/1071) | 安裝後睡眠異常 | 不改電源服務 | VM 測試不碰電源設定 | pending-vm |
| [#2913](https://github.com/HuhDept/WinRust/issues/2913) | 取代 explorer 後 Wallpaper Engine 無法啟動 | 不搶 WorkerW，不建立第二個 Progman | 與 #1232 同一張桌面截圖 | pending-vm |
| [#4564](https://github.com/HuhDept/WinRust/issues/4564) | 背景輪詢觸發定位指示 | 不做 Wi-Fi 輪詢 | 程式碼沒有定位或 Wi-Fi 輪詢 | host |
| [#4014](https://github.com/HuhDept/WinRust/issues/4014) | 無法打開資料夾 | MVP 保留原生 Explorer 資料夾視窗 | 與 #4385 同一輪檢查 | pending-vm |
| [#2455](https://github.com/HuhDept/WinRust/issues/2455) | 捷徑打開的是原生 explorer | MVP 本來就用原生資料夾視窗 | 與 #4385 同一輪檢查 | pending-vm |

## 簽章計畫

未簽章的 shell 執行檔容易被 Defender 誤判。這是已知風險。

1. CI 與 VM 測試先用未簽章建置，並在文件寫明。
2. 對外發布前，用程式碼簽章憑證簽署 `rust-shell.exe` 與 `rust-shell-guard.exe`。
3. 簽章後再跑一次 VM 測試，確認 Defender 沒有隔離。

## 這個骨架 PR 碰到的項目

#4162、#1120、#4605、#4059、#1232、#3770、#2094、#4025、#3852、#1134、#1744、#3860、#3893、#4237、#4604、#4000、#4538、#4464、#1171、#4163、#3945、#4561、#299、#338、#1011、#3515、#3672、#898、#819、#3783、#294、#1044、#1394、#4396、#4609、#4001、#4218、#4385、#257、#275、#425、#2644、#2422、#1337、#1914、#1296、#1424、#2326、#2950、#3559、#38、#1071、#2913、#4564、#4014、#2455。

## 工作列與視窗清單 PR 碰到的項目

#3893、#4059、#2950、#4605。視窗清單排除 cloaked、tool window、owned、`WS_EX_NOACTIVATE` 與非根視窗。重新整理改由 shell hook 與 WinEvent 觸發。

## 開始功能表 PR 碰到的項目

#1744、#3770、#2094、#3860、#1120。

## Guard 強化 PR 碰到的項目

#4162、#1394、#4025、#3893、#3515。啟動時間寫入 `guard-starts.txt`，guard 重開後仍計算 crash 視窗。`FreeConsole` 之後補上有效的標準控制代碼。停用標記與快捷鍵見 `docs/guard.md`。

## 多螢幕與 DPI PR 碰到的項目

#4464、#1171、#4605、#3945、#2326。每個螢幕各有一條工作列，高度用該螢幕自己的 DPI。

## 開始功能表視覺 PR 碰到的項目

#1744、#3860、#2094、#1120。搜尋框有圖示與提示文字。圖示非同步載入。電源動作收進圖示選單。

## 工作列視覺 PR 碰到的項目

#3860、#2094。工作列先畫標題，再非同步補上程序圖示。閒置按鈕不再鋪滿灰底。

## 工作列搜尋與指示條 PR 碰到的項目

#1744、#4561、#299、#1011、#3860、#2094。工作列搜尋打開開始功能表的搜尋框，不停用 Windows Search，也不改 Search 服務。

## 工作列工作檢視與顯示桌面 PR 碰到的項目

#3770、#3783、#294、#1424、#4604、#2094。工作檢視按鈕送出 Win+Tab，顯示桌面窄條送出 Win+D。不掛鍵盤鉤，也不攔截這兩個快捷鍵。開始標記改為 20px 四格窗格。工作列搜尋線寬改為與系統匣圖示相同。

## 工作列圖示線寬 PR 碰到的項目

#4605、#3945、#2094、#3770、#3783。工作列與系統匣向量圖示用 1.5px 反鋸齒線寬，並依視窗 DPI 縮放。截圖腳本用與 shell 相同的 DPI 覆寫來點搜尋，並在靜止畫面前記事本為前景，避免工作檢視搶走作用中狀態。

## 系統匣圖示 PR 碰到的項目

#4605、#3945、#2094、#4564。系統匣 Wi-Fi、音量與電池改回 Fluent 2 向量外形，線寬維持 1.5px。Wi-Fi 三道弧在 100% 至少隔 1px。音量畫喇叭與三道波。電池畫外框、電量與電極，填滿比例跟電量走。不做 Wi-Fi 輪詢，也不為了音量載入額外的 winmm。截圖另存系統匣 4 倍裁切。

## 開始功能表飛出面 PR 碰到的項目

#3860、#2094、#1120。開始功能表用 DWM `DWMSBT_TRANSIENTWINDOW` 畫 Acrylic，並以半透明 Fluent 色罩維持對比。高對比、關閉透明效果、或 DWM 呼叫失敗時，退回不透明 Fluent 飛出面。不使用 `WS_EX_LAYERED`。圖示先解析捷徑目標，再取不含連結箭頭的圖示。釘選名稱用 12px 標準字重，依詞界折成最多兩行，第二行才省略。電源圖示改用 Segoe Fluent Icons 的 PowerButton。推薦區只顯示本機最近啟動的應用，沒有紀錄就隱藏。搜尋框用細邊與焦點底線，空白時以次要文字色顯示「搜尋應用程式」，插入點在提示文字之前。

## 開始功能表 Acrylic 驗證 PR 碰到的項目

#1120、#2094。CI 記錄 `EnableTransparency` 與 `DwmSetWindowAttribute` 結果，並在高對比色塊桌布上截開始功能表。若日誌是 fallback，PR 要寫明效果未在 CI 上成立。

## 開始功能表 Acrylic 重現視窗 PR 碰到的項目

#1120、#2094。先用同一個 DWM Acrylic 設定開一個不清其他內容的空白視窗，客戶區保持透明。重現視窗要走 rust-shell 自己的 Win32 路徑，不要用封送錯誤的腳本視窗。色塊桌布不要在開始功能表後面鋪白底。若空白視窗看得到桌布，問題在我們的繪製；若空白視窗仍不透明，就是這台 CI runner 畫不出效果。

## 工作列 Mica PR 碰到的項目

#1120、#2094、#4025、#4605、#3945。工作列用 DWM `DWMSBT_MAINWINDOW` 畫 Mica，並以半透明 Fluent 色罩維持對比。高對比、關閉透明效果、或 DWM 呼叫失敗時，退回不透明 Fluent 工作列。不使用 `WS_EX_LAYERED`。工作列只在 `WM_PAINT` 重畫。效果可關。每個工作列用自己的 DPI。CI 記錄 `taskbar_backdrop` 的 `EnableTransparency`、`DwmSetWindowAttribute` 與 `path=mica` 或 `path=fallback`，並在同一張高對比色塊桌布上截工作列。若日誌是 fallback，或色塊沒有透進工作列，PR 要寫明效果未在 CI 上成立。

## explorer 對照與比較量測 PR 碰到的項目

#3893、#4059、#4385、#4014、#2455、#4464、#1171、#3770、#3783、#294、#1424、#4604。這個 PR 只寫對照表、比較腳本與 backlog 索引，不改 shell 執行路徑。比較腳本在 CI 用 `--dev`，不更換 runner 的 shell。VM 腳本只接受 `RustShellTest`。

## 開始功能表開關動效 PR 碰到的項目

#1120、#2094。開始功能表用 150ms 上滑打開、下滑關閉，只移動 HWND，不重畫整面。`SPI_GETCLIENTAREAANIMATION` 關閉、`RUST_SHELL_REDUCED_MOTION`、或效果關閉時，改為瞬間出現與消失。不使用 `WS_EX_LAYERED`，也不用會卡住訊息迴圈的 `AnimateWindow`。開始功能表仍可取得焦點，IME 候選字視窗規則不變。
