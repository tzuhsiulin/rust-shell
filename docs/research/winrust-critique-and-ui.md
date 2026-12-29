# WinRust 系統設計評析與 Shell UI 研究

> 資料時間：2026-12-30（台北時間）。WinRust 程式碼以 /workspace/ref-winrust 為準，commit `0702f03507488178f9b6c6fe740b2dc22568a591`（0702f03，2026-12-29 23:10 台北時間；`git pull` 顯示已是最新）。
> Issue 來自 GitHub REST API：共 4,601 筆 issues+PR，其中 issue 1,951 筆（open 213、closed 1,738）。此 repo 沒有開啟 Discussions（API `has_discussions: false`）。
> 外部網址都在 2026-12-30 用 curl 確認回傳 HTTP 200。意見一律標「我的看法」。

## 1) 架構

### 模組／外掛切分
來源：`docs/agents/architecture.md`、`README.md`「How the pieces fit」「What gets installed」@0702f03。

| 模組 | 執行檔 | 職責 |
|---|---|---|
| 安裝程式 | `WinRust.exe`（`plugin-launcher`，`src/`） | 內嵌所有元件並依相依順序安裝。系統變更先寫入 journal（`src/install/journal.rs`、`common/src/journal.rs`），解除安裝時回復。需要系統管理員權限 |
| 共用 crate | `common/`（winrust-common） | 翻譯、樣式、登錄檔、服務、MFT、journal 格式、視窗清單規則（`common/src/window_list.rs`） |
| topbar | `topbar.exe` | 工作列替代品：視窗按鈕、時鐘、音量、開始選單、快速設定、Alt+Tab、通知；會隱藏原生工作列 |
| ReShell | `reshell.exe`（`ReShell/`） | 熱鍵輔助；bar 掛掉時把它帶回來（`ReShell/src/watchdog.rs`） |
| rust-explorer | `rust-explorer.exe` | 檔案管理員、資源回收筒、桌面（`rust-explorer.exe --desktop`） |
| rs-shell | `rs-shell.exe`（`plugins/rs-shell/`） | 以使用者 shell 身分執行：桌布、Run 鍵與啟動資料夾、監督 topbar；topbar 一直掛掉時退回 explorer.exe |
| rust-search | `rs.exe`、`rs-launcher.exe` | NTFS 搜尋服務（讀 MFT、追 USN journal、用 named pipe 回答）與 Alt+Space 啟動器。README 寫明它會「Disables the Windows Search service, blocks SearchHost.exe, hides the taskbar search box」 |
| rtaskmgr-win32 | `Task manager.exe` | 工作管理員；`taskmgr.exe` 被重新導向到它（系統檔案本身不動） |
| 其他 | rust-settings、rs-wallpaper、rust-shortcuts、wintools、wiztree、photoview、oxid-settings、view-bar-spotify、debloat、purge | 設定、桌布、快捷鍵與各種小工具 |

### 元件之間怎麼溝通
- 架構文件原文：「Each program is its own exe; none of them links to another. They talk through files, named pipes and the registry.」
- **Named pipe**：`plugins/topbar/src/agent/pipe.rs`（`topbar --hook` 以使用者權限連到提權執行的 bar，而且只跟「同一個 exe」的伺服器溝通）；`plugins/rust-search/src/main.rs`、`watch.rs`（搜尋服務；`watch.rs` 會對不讀回應的用戶端設逾時）。
- **WM_COPYDATA**：16 個檔案用到。系統匣方面，`Shell_NotifyIcon` 的請求就是以 WM_COPYDATA 送到 `Shell_TrayWnd`（`plugins/topbar/src/tray/msg.rs`、`tray/proc.rs`）。
- **RegisterWindowMessageW**：17 個檔案用到，例如 `"SHELLHOOK"`（`plugins/topbar/src/startup.rs:188`）。
- **同步與探查**：CreateMutexW（19 檔，用來判斷單一實例或監督者）、CreateEventW（10 檔）、FindWindowW（35 檔；例如 rs-shell 用 `FindWindowW("topbar", …)` 判斷 bar 是否存在，見 `plugins/rs-shell/src/shell.rs`）。

### 程序模型
- topbar 和工作管理員由排程工作以提權方式啟動，不會跳 UAC（`docs/agents/gotchas.md`「Programs that run elevated」）。因為權限不同，一般權限程式送來的訊息會被 UIPI 擋掉，所以要用 `ChangeWindowMessageFilter`（11 檔；`plugins/topbar/src/startup.rs:208`）。
- 自動更新：`WinRust-update` 排程工作以 SYSTEM 身分在開機時和每小時執行（`README.md`）。
- overlay 的啟動：安裝時註冊登入觸發的 `rs-overlay` 工作（`LeastPrivilege`），建立失敗才改用 Run 鍵。註解說明 Run 鍵會被 Explorer 延後約 20 秒才執行（`src/install/explorer/mod.rs:179-187`）。排程工作的 XML 由 `src/task.rs` 產生，可選 `LogonTrigger`，執行層級可選 `HighestAvailable` 或 `LeastPrivilege`。
- rs-shell 的監督迴圈 `supervise()`：每秒檢查一次 bar 視窗。bar 連續約 6 秒不在、而且不是還在啟動中，就重啟它。`Restarts` 在 120 秒內最多允許 3 次啟動，超過就執行 `topbar --restore`，再呼叫 `start_shell_explorer()` 把工作階段交還 explorer（`plugins/rs-shell/src/shell.rs:239-257`、`plugins/rs-shell/src/restarts.rs`）。
- `bootstrap()` 的註解寫道：Windows 不會從使用者可寫入的資料夾啟動 shell（從 %LOCALAPPDATA% 開機會退回 explorer），所以 Program Files 裡的副本只負責轉交給真正的程式（`plugins/rs-shell/src/overlay.rs:241-245`）。
- Store app（設定、小算盤）需要 Explorer 原本提供的 immersive shell 服務。沒有 Explorer 時，rs-shell 會改啟動 `System32\ShellAppRuntime.exe`，而且必須用桌面使用者的一般權杖（`plugins/rs-shell/src/overlay.rs:49-56`）。

### Windows 整合 API
括號內是用到該 API 的檔案數，以 grep 統計，不含 vendor/。

| 類別 | API／介面 | 位置 |
|---|---|---|
| 工作區保留 | `SHAppBarMessage`（9）、`SPI_SETWORKAREA`（4）、`SPI_GETWORKAREA`（7） | `plugins/topbar/src/tray/appbar.rs`（沒有 explorer 時，自己管理第三方 AppBar 的註冊）、`placement/explorer_appbar.rs`、`placement/mod.rs` |
| 視窗事件 | `RegisterShellHookWindow`（1）、`SetWinEventHook`（10） | `plugins/topbar/src/startup.rs`；rs-shell 用 `EVENT_OBJECT_SHOW` 把跑出螢幕的對話框拉回來（`plugins/rs-shell/src/shell.rs`） |
| 鍵盤／滑鼠 | `SetWindowsHookExW`（7）、`WH_KEYBOARD_LL`（6）、`RegisterHotKey`（6） | `plugins/topbar/src/run/hook.rs`（Win 鍵、Alt+Tab、音量鍵等） |
| 系統匣 | `Shell_NotifyIcon`（5）、`Shell_TrayWnd` | `plugins/topbar/src/tray/` |
| 最小化視窗 | 未公開的 `SetTaskmanWindow`（用 GetProcAddress 取得） | `plugins/topbar/src/startup.rs:230-233` |
| DWM | `DwmRegisterThumbnail`（5，用於 Alt+Tab 和按鈕預覽）、`DWMWA_CLOAKED`（12）、`DwmSetWindowAttribute`（36） | `plugins/topbar/src/thumbs/mod.rs` |
| 縮圖工具列 | `ITaskbarList3::ThumbBarAddButtons` 等（9） | `plugins/topbar/src/thumbs/thumbbar/mod.rs` |
| COM | `IShellLinkW`（16）、`IApplicationActivationManager`（3）、`IVirtualDesktopManager`（2）、`IFileOperation`（11）、`IContextMenu`（6）、`IShellFolder`（6） | `common/src/apps/shell.rs`、`plugins/topbar/src/apps/alt_tab.rs`、`plugins/rtaskmgr-win32/src/sys/desktops.rs`、`plugins/rust-explorer/src/sh/` |
| 系統事件 | `WTSRegisterSessionNotification`（解鎖後重設工作區）、`RegNotifyChangeKeyValue`、`AddClipboardFormatListener`、`SHChangeNotifyRegister` | `plugins/topbar/src/placement/unlock.rs`、`common/src/shell_block/guard.rs`、`plugins/topbar/src/hist/mod.rs` |
| 桌面 | `Progman`／`WorkerW`；rust-explorer 的桌面註冊成 class `Progman`、標題 `rs-desktop` | `plugins/rs-shell/src/shell.rs`、`common/src/desktop.rs`、`plugins/rust-explorer/src/desk/` |
| 背景材質 | `SetWindowCompositionAttribute`／`DWMWA_SYSTEMBACKDROP_TYPE`（1） | `common/src/style/backdrop.rs` |
| DPI | `SetProcessDpiAwarenessContext`（11）、`GetDpiForWindow`（22） | — |
| 電源 | `shutdown.exe` 或 `InitiateShutdownW` | `common/src/power.rs`、`plugins/topbar/src/mac/system.rs` |
| 無障礙 | 只找到以 UI Automation **用戶端**身分讀取其他程式 UI 的用法（`plugins/view-bar-spotify/src/mirror.rs`）；整個 repo 沒有 `WM_GETOBJECT` | — |
| 繪圖 | 以 GDI／GDI+ 為主；D2D（8）、DirectWrite（4）；另有 vendored 的 `rust-glass` | — |
| 綁定 | 主要用 `windows-sys` 0.61.2 和 `windows` 0.62 | 各 `Cargo.toml` |

### 啟用／停用 shell 與退回機制
- `rs-shell --enable` 會寫入 `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon` 的 `Shell`，只影響目前使用者；`--disable` 則刪除這個值（`plugins/rs-shell/src/main.rs`）。
- 預設走的是 overlay 路線：`rs-shell --overlay` 和 explorer 並存。`HKCU\Software\rs-shell\ReplaceExplorer=1` 時，等 topbar 和桌面都出現後才結束 shell Explorer；安裝時會把 `AutoRestartShell` 設成 0（`src/install/explorer/mod.rs` 開頭註解）。
- `NativeDesktop=1` 會保留 Explorer 的桌面，只換工作列（`docs/native-desktop.md`）。
- Issue [#4107](https://github.com/HuhDept/WinRust/issues/4107)（open，功能提案）指出：overlay 模式下，每次登入 Windows 都會先啟動 explorer.exe，之後 rs-shell 才接手。提案內容是新增可選的 HKCU Winlogon Shell 模式，並在安全模式（`SM_CLEANBOOT != 0`）直接退回 explorer.exe。
- 解除安裝時，會清掉所有已載入使用者 hive 中指向自家 `rs-shell.exe` 的 `Winlogon\Shell`，其他程式設定的自訂 shell 不動（`src/install/explorer/folder_bindings.rs` 的 `clear_all_our_winlogon_shells`）。
- 救援方式：Ctrl+Alt+Del → 工作管理員 → 執行 `explorer.exe`，再移除 WinRust（`README.md`「Remove」）。

## 2) 弱點

### 使用者回報（附連結）
| 類別 | Issue | 內容 |
|---|---|---|
| 防毒／簽章 | [#3852](https://github.com/HuhDept/WinRust/issues/3852)（open） | Defender 在啟動前就把 v0.9.0 的 WinRust.exe 當成 `Trojan:Win32/Wacatac.B!ml` 隔離 |
| | [#275](https://github.com/HuhDept/WinRust/issues/275)、[#425](https://github.com/HuhDept/WinRust/issues/425) | Defender、Kaspersky 回報為木馬／惡意程式 |
| | `CODE_SIGNING.md` | 專案自己寫明「releases are not code-signed yet」 |
| | [#480](https://github.com/HuhDept/WinRust/issues/480) | 第三方網站 winrust.com 散布惡意程式，不是官方 repo 的問題 |
| 輸入法 | [#1120](https://github.com/HuhDept/WinRust/issues/1120)（open） | 取代 Explorer 後，微軟拼音的候選字視窗不出現。`docs/known-issues.md` 記錄的環境是 Windows 10 21H2 + v0.8.8，替代方案是改用舊版拼音引擎。維護者 12/23 留言表示「還沒有修復」。有使用者留言說換成 Arke 就正常 |
| Windows Search | [#299](https://github.com/HuhDept/WinRust/issues/299) | 安裝最後一步寫登錄失敗，回復也失敗，Windows Search 就一直停用 |
| | [#1011](https://github.com/HuhDept/WinRust/issues/1011) | 希望可以選擇保留 Windows 內建搜尋 |
| 服務調整 | [#338](https://github.com/HuhDept/WinRust/issues/338) | 移除 bloatware 服務後，桌面解析度變低，右鍵和拖放失效 |
| 登入交接 | [#4162](https://github.com/HuhDept/WinRust/issues/4162)（open） | v0.9.0 登入交接時沒有停止 Explorer，出現雙桌面。留言根據記錄判斷：overlay 在約 9 秒後放棄了一個只是啟動慢的 bar。留言也提到修正 #4453 已在 main |
| 桌面相容 | [#1232](https://github.com/HuhDept/WinRust/issues/1232)（open） | 和 Wallpaper Engine 爭奪 WorkerW 桌面層，持續重啟、閃爍 |
| | [#4237](https://github.com/HuhDept/WinRust/issues/4237)（open） | 閒置一小時後變成黑畫面 |
| 工作區 | [#4059](https://github.com/HuhDept/WinRust/issues/4059)（open） | Build 26340 上工作區彈回全螢幕，最大化視窗被 bar 蓋住 |
| 虛擬桌面 | [#294](https://github.com/HuhDept/WinRust/issues/294)（open） | Win+Tab 無法切換工作檢視／虛擬桌面 |
| 開始選單 | [#3770](https://github.com/HuhDept/WinRust/issues/3770)（open） | 程式當掉後按 Win 鍵，舊的開始選單也會一起跳出來 |
| | [#3860](https://github.com/HuhDept/WinRust/issues/3860)（open） | 開始選單的圖示要好幾秒才出現 |
| | [#1744](https://github.com/HuhDept/WinRust/issues/1744) | 從開始按鈕開啟的搜尋框無法輸入 |
| UI／UX | [#577](https://github.com/HuhDept/WinRust/issues/577) | 使用者說它看起來像 2000 年代的程式 |
| | [#438](https://github.com/HuhDept/WinRust/issues/438) | 桌面右鍵選單有 15 項，太長；剪貼簿是空的時候仍顯示「貼上」 |
| | [#2094](https://github.com/HuhDept/WinRust/issues/2094) | 在開始選單上 hover 時，GDI 重繪造成高 CPU 和輸入延遲 |
| 效能 | [#4025](https://github.com/HuhDept/WinRust/issues/4025) | v0.9.0 的 topbar 反覆喚醒 NVIDIA Optimus 獨顯，滑鼠週期性卡頓 |
| DPI | [#4605](https://github.com/HuhDept/WinRust/issues/4605)（open） | 混合 DPI 多螢幕時，rs-desktop 取到副螢幕的 DPI，圖示排列錯亂 |
| 相容性 | [#3672](https://github.com/HuhDept/WinRust/issues/3672)（open） | v0.9.0 上使用 XignCode 的遊戲無法啟動 |
| | [#3515](https://github.com/HuhDept/WinRust/issues/3515)（open） | 更新到 v0.9.0 後，權限／UAC 相關的副作用影響 anti-cheat 和系統更新 |
| 模組化 | [#3347](https://github.com/HuhDept/WinRust/issues/3347)（open） | 希望檔案總管和工作列的替換可以分開選 |
| 救援 | [#1394](https://github.com/HuhDept/WinRust/issues/1394)（closed） | 提案：topbar 或桌面反覆結束時，可能讓使用者沒有可用的工作列。維護者回應「recovery is welcome if it is small and can never make things worse」，之後為了精簡清單而關閉，並表示「This is not a final no」 |
| 輪詢 | [#3893](https://github.com/HuhDept/WinRust/issues/3893)（open） | 提案：把 rs-shell 裡固定 `thread::sleep(1s / 3s)` 的輪詢，改成 `WaitForMultipleObjects` 和事件 hook |

### 我的程式碼審查觀點
數據都是在 0702f03 上統計，不含 vendor/。
- **規模**：1,579 個 .rs 檔，共 339,898 行；光 topbar 就約 116k 行。我的看法：對一個 shell 來說規模很大，功能面很廣，但理解和審查的成本也高。
- **unsafe**：`unsafe` 出現 7,441 次（`unsafe fn` 2,696、`unsafe {` 4,413），但 `# Safety`／`// SAFETY` 註解只有 37 處。`transmute` 有 84 處。我的看法：Win32 程式本來就需要很多 unsafe，但缺少 SAFETY 說明，很難判斷每個呼叫的前置條件有沒有被滿足。
- **錯誤處理**：`.unwrap()` 4,331 次、`.expect(` 187 次、`panic!`／`unreachable!` 247 次、`let _ =` 1,759 次。我的看法：shell 一旦 panic 就等於整個桌面消失，所以應該優先處理錯誤，而不是 unwrap。`let _ =` 太多，失敗容易被默默吞掉；`docs/agents/gotchas.md` 自己也提醒過，不要用 `let _ =` 丟掉啟動子程序的錯誤。
- **結構**：`use super::*;` 有 1,476 處，`thread_local!` 有 453 處，`static mut` 為 0。`docs/adr/0001-module-size-and-structure.md` 承認過去有大型單體檔案（例如 fly.rs 約 2,900 行），因此訂出 300 行目標、500 行上限。目前非測試的 .rs 檔中，仍有 33 個超過 500 行。我的看法：用 glob 匯入加上 thread_local 全域狀態，模組之間的相依關係不容易看出來。
- **重複程式碼**：`fn wide`（把字串轉成以 NUL 結尾的 UTF-16）的定義有 32 處，分散在各模組。
- **輪詢**：`thread::sleep` 有 203 處；rs-shell 的監督迴圈每秒醒來一次（`plugins/rs-shell/src/shell.rs:255`），這一點和 #3893 的描述一致。
- **寫死的路徑**：`C:\Windows`／`C:\Program Files` 形式的字串有 27 處。
- **測試**：`#[test]` 有 4,464 個，純邏輯（例如 `common/src/window_list.rs` 的視窗篩選規則）被拆出來做主機端測試，這是優點。不過 `docs/agents/gotchas.md` 寫明 `src/install/` 沒有在實際系統上完整跑過。
- **提權執行的 bar**：我的看法：以系統管理員權限長時間執行 UI 程序，會擴大攻擊面。專案本身也為此加了防護，例如 `trust_env()`、`LOAD_LIBRARY_SEARCH_SYSTEM32`（`docs/agents/gotchas.md`）。
- **系統匣訊息**：`tray/msg.rs` 註解寫到，任何程序都可以送 WM_COPYDATA，所以太短的 payload 會被丟棄。我的看法：模擬 Shell_TrayWnd 等於開了一個接受任意程序訊息的入口，解析時一定要嚴格驗證。

## 3) Shell UI 設計資源
以下網址都已確認回傳 200。

| 來源 | URL | 可參考的內容 |
|---|---|---|
| Fluent 2 | https://fluent2.microsoft.design/ | 微軟的設計系統 |
| Windows app design | https://learn.microsoft.com/en-us/windows/apps/design/ | Windows 應用程式設計指南首頁 |
| Mica | https://learn.microsoft.com/en-us/windows/apps/design/style/mica | 長時間顯示的視窗背景材質 |
| Acrylic | https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic | 暫時性介面（選單、flyout）的材質 |
| Materials | https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/materials | 材質總覽 |
| Geometry（圓角） | https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry | 圓角半徑規範 |
| Motion | https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/motion | 動態效果原則 |
| Color | https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/color | 色彩與主題 |
| Title bar | https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design | 標題列設計 |
| Touch targets | https://learn.microsoft.com/en-us/windows/apps/develop/input/guidelines-for-targeting | 觸控目標大小 |
| Accessibility overview | https://learn.microsoft.com/en-us/windows/apps/design/accessibility/accessibility-overview | 無障礙總覽 |
| Keyboard accessibility | https://learn.microsoft.com/en-us/windows/apps/design/accessibility/keyboard-accessibility | 鍵盤操作 |
| High contrast | https://learn.microsoft.com/en-us/windows/apps/design/accessibility/high-contrast-themes | 高對比主題 |
| UI Automation (Win32) | https://learn.microsoft.com/en-us/windows/win32/winauto/entry-uiauto-win32 | 讓螢幕閱讀器讀得到自繪 UI |
| High DPI | https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows | Win32 程式的 DPI 縮放 |
| Dark/Light themes (Win32) | https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-windows-themes | Win32 程式支援深色模式 |
| Windows App SDK | https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/ | — |
| WinUI Gallery | https://github.com/microsoft/WinUI-Gallery | 控制項範例 |
| Apple HIG：Designing for macOS | https://developer.apple.com/design/human-interface-guidelines/designing-for-macos | macOS 設計 |
| Apple HIG：The menu bar | https://developer.apple.com/design/human-interface-guidelines/the-menu-bar | 選單列 |
| Apple HIG：Dock menus | https://developer.apple.com/design/human-interface-guidelines/dock-menus | Dock 選單。註：`/dock` 和 `/the-dock` 這兩個網址回傳 404，目前 HIG 沒有獨立的 Dock 頁面 |
| Apple HIG：Materials | https://developer.apple.com/design/human-interface-guidelines/materials | Liquid Glass |
| Apple HIG：Searching | https://developer.apple.com/design/human-interface-guidelines/searching | 搜尋 |
| GNOME HIG | https://developer.gnome.org/hig/ | 設計原則、模式 |
| GNOME HIG：Search | https://developer.gnome.org/hig/patterns/nav/search.html | 搜尋模式 |
| GNOME HIG：Notifications | https://developer.gnome.org/hig/patterns/feedback/notifications.html | 通知 |
| KDE HIG | https://develop.kde.org/hig/ | Plasma 的設計慣例 |
| elementary HIG | https://docs.elementary.io/hig | — |
| NN/g：Contextual Menus | https://www.nngroup.com/articles/contextual-menus/ | 右鍵選單 |
| NN/g：Search: Visible and Simple | https://www.nngroup.com/articles/search-visible-and-simple/ | 搜尋 |
| NN/g：Drop-down menus | https://www.nngroup.com/articles/drop-down-menus/ | 下拉選單 |
| NN/g：Menu Design | https://www.nngroup.com/articles/menu-design/ | 選單設計 |
| Material Design 3 | https://m3.material.io/ | — |
| Laws of UX | https://lawsofux.com/ | 例如 Aesthetic-Usability Effect、Choice Overload、Cognitive Load |
| WCAG 2.2 對比 | https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html | 對比標準 |
| WCAG 2.2 目標大小 | https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html | 目標大小標準 |

沒能驗證的：Microsoft Design 或 Windows Experience Blog 上專門談 Windows 11 開始選單／工作列設計的文章。`blogs.windows.com/windowsexperience/2021/06/24/introducing-windows-11/` 回傳 403，所以這裡不引用。

## 4) 現代 shell UI 趨勢與最佳實務
- **材質**：Mica 是不透明的動態材質，只取樣一次桌布，適合長時間顯示的視窗；視窗失去焦點時會退回中性色；高對比模式下會改用使用者選的背景色（Mica 文件）。Acrylic 建議用在選單、flyout 這類暫時性介面，並避免多層疊加（Acrylic 文件）。Apple 的 Liquid Glass 是控制項和導覽用的「功能層」，浮在內容層之上；官方建議「Use Liquid Glass effects sparingly」（Apple Materials）。我的看法：工作列和開始選單屬於長時間顯示的介面，用 Mica 類的材質比較合適；彈出選單才用 Acrylic。
- **圓角**：Windows 11 的規範是頂層容器（視窗、flyout、對話框）8px，頁內元素（按鈕、清單底色）4px；視窗貼齊或最大化時不圓角（Geometry 文件）。
- **動態效果**：Motion 文件列出 Connected、Consistent、Responsive、Delightful 四個原則，並舉例「All taskbar flyouts slide up when invoked, and slide down when dismissed」。
- **深色模式與主題**：Win32 程式要自己處理深色／淺色主題（apply-windows-themes 文件）。OneCommander 把 Mica、Acrylic 和可編輯的主題檔當成賣點（https://onecommander.com/）。
- **觸控目標**：一般建議 7.5mm 見方，約等於 135 PPI、1.0x 縮放下的 40x40 像素（touch targets 文件）。
- **無障礙**：鍵盤操作應視為主要的互動方式，不是備援（keyboard accessibility 文件）。自繪的 Win32 UI 要讓螢幕閱讀器讀得到，需要透過 UI Automation 提供資訊（UI Automation 文件）。WinRust 的 issue 標籤中，`accessibility` 只出現在 1 筆 issue 上。
- **DPI**：Win32 程式不會自動處理 DPI 縮放，沒處理好會模糊或尺寸不對（High DPI 文件）。WinRust 的 #4605 就是混合 DPI 造成的實際案例。
- **搜尋優先的啟動器**：NN/g 指出使用者把搜尋當成迷路時的「escape hatch」，搜尋應該簡單、而且到處都能用。GNOME HIG 建議項目多到不容易全部顯示時提供搜尋，但也提醒「should not be relied on exclusively」。
- **選單**：NN/g 認為右鍵選單應該只放和目前對象相關的少量動作，避免畫面雜亂。對照 WinRust #438：桌面右鍵選單有 15 項，而且剪貼簿是空的時候仍顯示「貼上」。
- **美感與可用性**：Laws of UX 的 Aesthetic-Usability Effect 指出，使用者往往覺得好看的設計比較好用；Choice Overload 則說明選項太多會讓人不知所措。

## 6) 檔案總管能改到什麼程度

### (a) 換 shell 不等於換檔案總管視窗
- 換掉 Winlogon 的 Shell，只是換掉登入後負責桌面和工作列的程式。資料夾視窗仍然由 `explorer.exe` 以一般視窗的形式開啟。我的看法：所以自訂 shell 預設只換掉外層 UI，資料夾視窗還是 Windows 原本的外觀。
- **原生 Explorer 本身可以調整的部分**：
  - 檢視模式：Microsoft 支援頁面寫到，可以在 View 選擇 icons、list、details 等，也有 Compact view（https://support.microsoft.com/en-us/windows/experience/fileexplorer/file-explorer-in-windows）。
  - 深色／淺色主題：https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-windows-themes
  - 詳細資料檢視的欄位來自 Windows 屬性系統（property system）：https://learn.microsoft.com/en-us/windows/win32/properties/propdesc-schema-entry
  - 資料夾範本：我沒找到可以引用的 Microsoft Learn 頁面，這裡不下結論。
- **第三方修改工具**：
  - StartAllBack：可以改 Explorer 的 ribbon 和命令列、把詳細資料窗格移到底部、換掉舊式搜尋框，也能改右鍵選單（https://www.startallback.com/）。
  - Open-Shell：提供 Explorer 工具列和狀態列（README：「Toolbar for Windows Explorer」「Explorer status bar」，https://github.com/Open-Shell/Open-Shell-Menu）。
  - ExplorerPatcher：README 主要講工作列、開始選單和 Alt+Tab（https://github.com/valinet/ExplorerPatcher）。
  - Windhawk：有多個針對 File Explorer 的 mod，例如 Details Auto-Fit Columns、Navigation Pane Customizer、Address Bar Home Button（https://windhawk.net/）。
  - 我的看法：這些工具都是修改或掛鉤 explorer.exe，本質上仍是原本的 Explorer。
- **擴充點**（都是擴充 Explorer，不是取代它）：

| 擴充點 | 文件 |
|---|---|
| Shell namespace extension（虛擬資料夾） | https://learn.microsoft.com/en-us/windows/win32/shell/nse-works |
| Property handler（屬性處理常式；舊的 IColumnProvider 已被屬性系統取代，這是我的理解，該頁沒有直接這樣寫） | https://learn.microsoft.com/en-us/windows/win32/properties/building-property-handlers-property-handlers |
| Thumbnail provider | https://learn.microsoft.com/en-us/windows/win32/shell/thumbnail-providers |
| Preview handler | https://learn.microsoft.com/en-us/windows/win32/shell/preview-handlers |
| Icon overlay handler | https://learn.microsoft.com/en-us/windows/win32/shell/how-to-implement-icon-overlay-handlers |
| Context menu handler | https://learn.microsoft.com/en-us/windows/win32/shell/context-menu-handlers |
| IExplorerCommand | https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-iexplorercommand |
| PowerToys 的預覽窗格／縮圖附加元件（實際例子） | https://learn.microsoft.com/en-us/windows/powertoys/file-explorer |

### (b) 重做檔案管理員的專案
| 專案 | 開源／授權 | 繪製方式（依原始碼或官網） |
|---|---|---|
| WinRust rust-explorer | 開源（MIT OR Apache-2.0） | 自己繪製：`plugins/rust-explorer/src/main.rs` 開頭寫「Virtual list (LVS_OWNERDATA, only visible rows are asked for text/icon), system icons, tabs, IFileOperation…, real shell context menu」。清單用 `SysListView32` 搭配 `LVS_OWNERDATA`（`listing/pictures/mod.rs`）。整個 rust-explorer 裡沒有 `IExplorerBrowser`。`shellwin.rs` 裡**自己實作**了 `IShellView`／`IShellBrowser`，目的是讓 `SHOpenFolderAndSelectItems`（瀏覽器的「在資料夾中顯示」）能找到它，並不是拿來顯示資料夾內容 |
| Files | 開源（MIT） | C#/.NET WinUI 3 應用程式（`AGENTS.md`）。`FolderViewSite.cs` 實作 `IShellView` 等介面，當作命令的 site，不是拿來顯示 |
| Arke | 開源（AGPL-3.0） | Rust + GPUI，GPU 繪製（https://github.com/Koimsurai/Arke）。`viewsite.rs` 說明它建立一個「stand-in view」，讓 Photos 之類的程式能依資料夾順序前後翻頁。RustShell 的程式碼把內附的 `RustFiles\rustfiles.exe` 稱為 arke（`/workspace/ref-rustshell/src/platform.rs`） |
| Explorer++ | 開源（GPL-3.0） | 自己繪製清單；`ShellView.cpp` 裡的 `IShellView::CreateViewWindow` 回傳 `E_NOTIMPL`，`ShellBrowserImpl.h` 則用 `IShellFolder` 列舉項目（https://github.com/derceg/explorerplusplus） |
| OneCommander | 不開源（免費家用，Pro 一次買斷） | 官網寫到 Miller columns、雙窗格，以及 Mica／Acrylic 主題（https://onecommander.com/）。是否使用 IShellView：未查證 |
| Directory Opus | 不開源 | 自稱「complete replacement for Explorer」（https://www.gpsoft.com.au/）。繪製方式：未查證 |
| XYplorer | 不開源 | 分頁、雙窗格、可攜式（https://www.xyplorer.com/）。繪製方式：未查證 |
| Total Commander | 不開源 | 左右兩個檔案視窗（https://www.ghisler.com/）。繪製方式：未查證 |
| Cairo Desktop | 開源（Apache-2.0，cairoshell/cairoshell） | Dynamic Desktop 讓桌面本身可以直接瀏覽資料夾；menu bar 上有 folder stacks（https://cairodesktop.com/） |

我的看法：我實際看過原始碼的四個開源專案（rust-explorer、Files、Arke、Explorer++），都是自己繪製清單，只在需要和 shell 命令或「在資料夾中顯示」互通時，才自己實作 `IShellView` 當作 site。系統本身提供了可以裝入 Explorer 檢視的 `IExplorerBrowser`（https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-iexplorerbrowser），但這幾個專案都沒有用它來顯示內容。

### (c) 上限與限制
- **WinRust 確實會重新導向「開啟資料夾」**：安裝時把 `HKCU\Software\Classes` 底下 `Directory`、`Folder`、`Drive` 的 `shell\open\command` 指向 `rust-explorer.exe "%1"`，並把 `DelegateExecute` 清空。原始碼註解說明原因：「while it is set, Windows ignores the command and uses Explorer's built-in handler」。其他檔案管理員（Directory Opus、Total Commander）原本的設定會先匯出，解除安裝時再匯回（`src/install/explorer/mod.rs:150-177`，`RX_FOLDERS` 定義在同檔第 42 行）。
- **重新導向有漏洞**：
  - [#4552](https://github.com/HuhDept/WinRust/issues/4552)（open）：QQ NT 的「開啟資料夾」跳出原生的開啟對話框，而不是 rust-explorer。
  - [#4385](https://github.com/HuhDept/WinRust/issues/4385)（open）：雙擊 7z 壓縮檔會叫出 Windows 原生的 explorer。
  - [#3559](https://github.com/HuhDept/WinRust/issues/3559)：Explorer 不是 shell 時，`openwith.exe` 的「選擇應用程式」對話框不會顯示。
  - `shellwin.rs` 的註解：如果當下沒有已存在的視窗，「Show in folder」會讓 Windows 啟動資料夾的處理程式，然後等待 20 秒。
- **其他程式裡的對話框**：`IFileDialog` 是通用檔案對話框（https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ifiledialog），由各個程式自己呼叫，內容是 Windows 的 shell 檢視。我的看法：自訂 shell 只能控制自己畫出來的東西；其他程式的開檔／存檔對話框、內容選單裡的 shell 擴充、內容預覽等，仍然是 Windows 原本的 UI。
- **我的看法（上限）**：要做到「所有開啟資料夾的動作都進到自己的檔案管理員」很難完全做到。比較務實的做法是：MVP 階段繼續沿用原生 Explorer 視窗，之後再另外做檔案管理員，或整合 Arke 這類現成的開源專案。

## 5) 對我們 rust-shell 的建議（我的看法）
**值得從 WinRust 借用的做法**
- 把 shell 本體和監督者分開：rs-shell 監督 topbar，失敗太多次就交還 explorer。我們的 `rust-shell-guard.exe` 走的是同一個方向。
- 重啟次數要有上限，而且要分辨「啟動慢」和「真的死掉」。#4162 就是把啟動慢的 bar 誤判成死掉；修正方式是用單一實例 mutex 判斷程式還在執行（`bar_running()`）。guard 應該等子程序結束，或確認它還活著，不要只看視窗在不在。
- 記錄檔寫到 `%LOCALAPPDATA%`（rs-shell 寫 `%LOCALAPPDATA%\rs-shell\log.txt`）。shell 沒有主控台，記錄檔是唯一能追查問題的地方。
- 純邏輯和 Win32 呼叫分開，讓純邏輯可以在任何主機上測試（`common/src/window_list.rs`、ADR-0001）。
- 視窗篩選規則：排除 cloaked 視窗、tool window、輔助類別（`plugins/topbar/src/apps/winfilter.rs`）。
- 沒有 explorer 時，記得處理 Store app 需要的 `ShellAppRuntime.exe`，以及最小化視窗會變成桌面上的標題殘影（`SetTaskmanWindow`、`SPI_SETMINIMIZEDMETRICS`）。

**應該避免的做法**
- 不要停用 Windows Search、不要調整服務、不要用 IFEO 重新導向系統程式。這些做法帶來誤判風險和副作用（#299、#338、#3672、#3515）。
- shell 本身不要提權執行。WinRust 也註明「the shell side must never run elevated」。
- 避免大量 unwrap、`let _ =` 吞掉錯誤、用 sleep 輪詢，以及 `use super::*` 搭配 thread_local 全域狀態。
- 不要依賴未公開的 API（例如 `SetTaskmanWindow`）。
- 安裝位置不要放在使用者可寫入的資料夾（`bootstrap()` 的註解）。
- 發布時要考慮簽章程式碼；未簽章加上 shell 替換的行為，容易被防毒軟體誤判。

**IME（#1120）**
- 在 Windows 10 上取代 Explorer 後，微軟拼音的候選字視窗不出現，而且這個問題還沒修復。
- 建議：在 Hyper-V VM 裡，分別用 Windows 10 和 Windows 11 測試注音和微軟拼音的候選字視窗，並把「保留 Explorer 桌面、只換工作列」當成相容模式。這是從 WinRust 的 NativeDesktop 模式得到的靈感。

**UI 方向**
- 外觀貼近 Windows 11：圓角依規範用 8px／4px；長時間顯示的工作列用 Mica 類材質，彈出選單用 Acrylic；跟隨系統的深色／淺色設定。
- 開始選單以搜尋為主，但保留可以瀏覽的程式清單；右鍵選單只放相關的少量項目，不能用的項目直接隱藏。
- 第一天就把鍵盤操作、可見的焦點框、高對比模式和 UI Automation 納入設計；一開始就宣告 Per-Monitor V2 DPI 感知，並在混合 DPI 的多螢幕上測試。
- 觸控目標以 40x40 px（100% 縮放）為基準。
- 動態效果要短、而且前後一致，例如工作列的彈出面板一律由下往上滑入。

## 原始資料
- GitHub API 下載：`/workspace/rust-shell-research/gh/`
- 檔案管理員原始碼 clone：`/workspace/ref-fm/`（Arke 00edfa5、explorerplusplus 2cf2037、Files 30d4671）
