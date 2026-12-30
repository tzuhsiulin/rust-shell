# explorer.exe 功能對照

rust-shell 要取代 explorer 作為 shell 的全部功能。每一列都有可量的指標。只有實測贏過 explorer 的同一指標，該列才算完成。沒有量到就寫未量測。

狀態：

- `done`：已實作，且已用同一指標證明優於 explorer
- `partial`：已有部分實作，或沿用系統元件，但尚未量測，或尚未證明優於 explorer
- `missing`：尚未提供

目前沒有任何一列是 `done`。比較數字見 [`docs/explorer-compare-results.md`](explorer-compare-results.md)。

計畫欄：

- 自建：我們自己畫、自己處理
- 沿用系統：繼續用 Windows 既有程序或 API
- 裝載原生視窗：叫出系統既有視窗，shell 仍是 rust-shell

## 計數

| 狀態 | 列數 |
| --- | --- |
| done | 0 |
| partial | 48 |
| missing | 37 |
| 合計 | 85 |

## 階段順序

1. 先把比較量測跑起來，並補齊其他程式依賴的 shell 協定：`TaskbarCreated`、`ITaskbarList3`、Toast 裝載、`IApplicationActivationManager`、啟動資料夾與 Run 機碼。
2. 日常 shell：桌面圖示、系統匣飛出面、日曆、Win+X、執行對話框、工作列釘選、分組、Jump List、縮圖。
3. 視窗管理：Alt+Tab、工作檢視、虛擬桌面、貼齊。能沿用系統元件就沿用，但取代 explorer 之後必須仍可用，而且更快。
4. 檔案總管完整取代。這是最大的一塊，包含導覽、索引標籤、預覽、搜尋、複製移動、回收筒、網路、OneDrive、shell 擴充、拖放與內容。在自有檔案視窗贏過 explorer 之前，先讓「呼叫原生資料夾視窗」這條路徑可量、可用。
5. 其餘打磨。每一列都要有 explorer 對照數字。

## 對照表

| # | 功能 | 今日擁有者 | 我們的狀態 | 計畫 | 指標 |
| --- | --- | --- | --- | --- | --- |
| 1 | 底層桌面視窗 | explorer 建立桌面；我們已有自己的底層視窗 | partial | 自建 | 登入到桌面可見的毫秒；未量測 |
| 2 | 桌布 | explorer 讀桌布設定並繪製 | partial | 自建。已用 `SPI_GETDESKWALLPAPER` 畫桌布 | 換桌布到畫面更新的毫秒；未量測 |
| 3 | 桌面圖示 | explorer 桌面清單 | missing | 自建。見 #4 | 圖示出現時間、點擊到開啟的毫秒；未量測 |
| 4 | 桌面右鍵選單 | explorer | missing | 自建。見 #19 | 右鍵到選單出現的毫秒；未量測 |
| 5 | Win+D 顯示桌面 | 系統快捷鍵；explorer 也處理顯示桌面 | partial | 沿用系統。按鈕送出 Win+D，不攔截快捷鍵 | Win+D 到桌面可見的毫秒；未量測 |
| 6 | 顯示桌面 Peek | explorer 工作列 | missing | 自建。見 #19 | 懸停到預覽的毫秒；未量測 |
| 7 | 桌面拖放 | explorer | missing | 自建。見 #19 | 放下到圖示出現的毫秒；未量測 |
| 8 | 桌面系統圖示與回收筒 | explorer | missing | 自建。見 #19 | 圖示出現與開啟回收筒的毫秒；未量測 |
| 9 | AppBar 工作區 | explorer 工作列；我們用 `SHAppBarMessage` | partial | 自建 | 最大化視窗底邊是否停在工作列上；未量測 |
| 10 | 工作列視窗按鈕 | explorer | partial | 自建。`EnumWindows` 加 ShellHook | 建立視窗到按鈕出現的毫秒；未量測 |
| 11 | 工作列釘選 | explorer | missing | 自建。見 #18 | 釘選後啟動延遲；未量測 |
| 12 | 工作列分組 | explorer，依 AppUserModelID | missing | 自建。見 #18 | 同分組切換延遲；未量測 |
| 13 | Jump List | explorer | missing | 自建。見 #18 | 右鍵到清單出現的毫秒；未量測 |
| 14 | 縮圖與即時預覽 | explorer 與 DWM | missing | 自建，縮圖可向 DWM 要。見 #18 | 懸停到縮圖出現的毫秒；未量測 |
| 15 | 縮圖工具列 | explorer，`ITaskbarList3` | missing | 自建。見 #18 | 工具列按鈕反應毫秒；未量測 |
| 16 | 工作列進度列 | explorer，`ITaskbarList3::SetProgressValue` | missing | 自建。見 #18 | 進度更新延遲；未量測 |
| 17 | 重疊徽章 | explorer，`ITaskbarList3::SetOverlayIcon` | missing | 自建。見 #18 | 徽章出現延遲；未量測 |
| 18 | 多螢幕工作列 | explorer | partial | 自建。每個螢幕已建一條列，完整行為見 #3 | 副螢幕工作列出現與工作區；未量測 |
| 19 | 工作列右鍵與視窗排列 | explorer | missing | 自建。見 #21 | 右鍵到選單出現的毫秒；未量測 |
| 20 | 工作列自動隱藏 | explorer | missing | 自建。見 #21 | 滑到邊緣到工作列出現的毫秒；未量測 |
| 21 | 工作列位置 | explorer | missing | 自建。見 #15、#21 | 改位置後工作區重算毫秒；未量測 |
| 22 | 顯示桌面按鈕 | explorer | partial | 自建。窄條送出 Win+D | 點擊到桌面可見的毫秒；未量測 |
| 23 | 工作列搜尋按鈕 | explorer 與 SearchHost | partial | 自建搜尋框。Windows Search 索引見 #8 | 點擊到搜尋可輸入的毫秒；未量測 |
| 24 | 工作檢視按鈕 | explorer 送出工作檢視 | partial | 沿用系統。按鈕送出 Win+Tab | 點擊到工作檢視出現的毫秒；未量測 |
| 25 | 工作列閃爍 `HSHELL_FLASH` | explorer | missing | 自建。見 #24 | 閃爍開始延遲；未量測 |
| 26 | 工作列按鈕拖曳重排 | explorer | missing | 自建。見 #18 | 放下到新順序出現的毫秒；未量測 |
| 27 | 開始功能表 | Windows 11 上多半是 `StartMenuExperienceHost`；舊路徑在 explorer | partial | 自建 | 開啟延遲；未量測 |
| 28 | 開始功能表釘選 | Start 與 explorer | partial | 自建。目前取捷徑清單前段當釘選區 | 釘選區出現時間；未量測 |
| 29 | 所有應用程式 | Start | partial | 自建 | 打開全部應用的毫秒；未量測 |
| 30 | 開始搜尋 | SearchHost 與 Start | partial | 自建捷徑過濾。檔案索引見 #8 | 輸入到結果出現的毫秒；未量測 |
| 31 | 開始建議項目 | Start | partial | 自建。只顯示本機最近啟動 | 建議列出現時間；未量測 |
| 32 | 電源選單 | Start 與 explorer | partial | 自建。登出、重新啟動、關機 | 點擊到動作送出的毫秒；未量測 |
| 33 | 使用者圖示 | Start | partial | 自建。目前顯示名稱，點擊沒有帳戶選單 | 選單開啟毫秒；未量測 |
| 34 | Win 鍵開啟開始 | explorer 與 Start | missing | 自建。目前不攔截 Win 鍵，見 WinRust #3770 | Win 鍵到開始出現的毫秒；未量測 |
| 35 | 開始功能表 Jump List | Start 與 explorer | missing | 自建。見 #18 | 右鍵到清單出現的毫秒；未量測 |
| 36 | 通知區圖示 | explorer | partial | 自建。已建立 `Shell_TrayWnd` 並收 `WM_COPYDATA` | 圖示出現延遲；未量測 |
| 37 | 通知區溢位 | explorer | partial | 自建 | 打開溢位的毫秒；未量測 |
| 38 | 系統圖示 | explorer | partial | 自建。已畫 Wi-Fi、音量、電池 | 狀態更新延遲；未量測 |
| 39 | 通知區工具提示 | explorer | partial | 自建。已保存 tip，顯示路徑未量測 | 懸停到提示出現的毫秒；未量測 |
| 40 | 通知區點擊轉發 | explorer | partial | 自建 | 點擊到應用收到回呼的毫秒；未量測 |
| 41 | `TaskbarCreated` 廣播 | explorer | missing | 自建。見 #24 | 工作列重現後圖示重加的毫秒；未量測 |
| 42 | 快速設定 | `ShellExperienceHost` 或系統飛出面 | missing | 自建或裝載原生視窗。見 #5 | 開啟延遲；未量測 |
| 43 | Toast 裝載 | explorer 與系統通知平台 | missing | 自建。見 #24 | toast 出現延遲；未量測 |
| 44 | 通知中心 | `ShellExperienceHost` | missing | 自建或裝載原生視窗。見 #6 | 開啟延遲；未量測 |
| 45 | 時鐘 | explorer | partial | 自建 | 時鐘更新是否準時；未量測 |
| 46 | 日曆飛出面 | explorer 與 `ShellExperienceHost` | missing | 自建。見 #7 | 點擊到日曆出現的毫秒；未量測 |
| 47 | Win+X | explorer | missing | 自建。見 #20 | 快捷鍵到選單出現的毫秒；未量測 |
| 48 | Alt+Tab | explorer | missing | 自建或在取代後確認系統仍提供。見 #25 | 切換延遲；未量測 |
| 49 | Ctrl+Alt+Tab | explorer | missing | 同 #48。見 #25 | 切換延遲；未量測 |
| 50 | 工作檢視 | 系統與 explorer | partial | 沿用系統。見 #25 | Win+Tab 到畫面出現的毫秒；未量測 |
| 51 | 虛擬桌面 | 系統與 explorer | partial | 沿用系統。見 #25 | 切換桌面延遲；未量測 |
| 52 | 貼齊與貼齊版面 | 系統視窗管理員，explorer 提供部分 UI | partial | 沿用系統，必要時自建。見 #10 | 貼齊完成毫秒；未量測 |
| 53 | 貼齊群組 | explorer | missing | 自建。見 #10 | 還原群組延遲；未量測 |
| 54 | Win+E | explorer | partial | 沿用系統先開原生資料夾視窗。完整取代見 #22 | 快捷鍵到視窗出現的毫秒；未量測 |
| 55 | Win+R 執行 | explorer | missing | 自建或呼叫系統執行對話框。見 #20 | 快捷鍵到對話框出現的毫秒；未量測 |
| 56 | Win+數字 | explorer | missing | 自建。見 #20 | 快捷鍵到啟動或切換的毫秒；未量測 |
| 57 | 其餘 Win 快捷鍵 | 系統、explorer、Start、SearchHost | partial | 不攔截系統快捷鍵；缺的由我們補。見 #20 | 各快捷鍵反應毫秒；未量測 |
| 58 | Ctrl+Shift+Esc | 系統工作管理員 | partial | 沿用系統 | 開啟延遲；未量測 |
| 59 | 執行對話框 | explorer | missing | 自建或呼叫系統對話框。見 #20 | 開啟延遲；未量測 |
| 60 | 檔案總管視窗 | explorer | partial | 先裝載原生視窗，之後自建。見 #22 | 開啟到視窗可見的毫秒；未量測 |
| 61 | 檔案總管導覽 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 進入資料夾的毫秒；未量測 |
| 62 | 檔案總管索引標籤 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 新索引標籤延遲；未量測 |
| 63 | 預覽窗格 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 選取到預覽出現的毫秒；未量測 |
| 64 | 檔案縮圖 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 縮圖出現時間；未量測 |
| 65 | 檔案總管搜尋 | explorer 與 Windows Search | partial | 先沿用原生視窗，之後自建。見 #22 | 查詢到結果的毫秒；未量測 |
| 66 | 複製移動進度與衝突 UI | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 複製完成時間與衝突對話框延遲；未量測 |
| 67 | 資源回收筒 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 開啟與清空時間；未量測 |
| 68 | 網路與 OneDrive | explorer 與 OneDrive | partial | 先沿用原生視窗，之後自建。見 #22 | 列出網路位置的毫秒；未量測 |
| 69 | shell 擴充與右鍵選單 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 右鍵到選單出現的毫秒；未量測 |
| 70 | 檔案拖放 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 放下到完成的毫秒；未量測 |
| 71 | 內容對話框 | explorer | partial | 先沿用原生視窗，之後自建。見 #22 | 開啟延遲；未量測 |
| 72 | 卸除式媒體自動執行 | explorer | missing | 自建。見 #23 | 插入到提示出現的毫秒；未量測 |
| 73 | 啟動資料夾 | explorer 在登入後執行 | missing | 自建。見 #23 | 登入到啟動項跑完的毫秒；未量測 |
| 74 | Run / RunOnce 機碼 | explorer | missing | 自建。見 #23 | 登入到 Run 項啟動的毫秒；未量測 |
| 75 | ShellHook | explorer 註冊；我們在主工作列呼叫 `RegisterShellHookWindow` | partial | 自建 | 視窗事件到工作列更新的毫秒；未量測 |
| 76 | AppBar 協定 | 系統 `SHAppBarMessage`；我們已註冊 | partial | 自建 | 其他 AppBar 變更後重排毫秒；未量測 |
| 77 | 系統匣協定 | explorer；我們已提供 `Shell_TrayWnd` | partial | 自建 | `Shell_NotifyIcon` 到圖示出現的毫秒；未量測 |
| 78 | `ITaskbarList3` | explorer | missing | 自建。見 #18、#24 | 進度或徽章更新延遲；未量測 |
| 79 | `IApplicationActivationManager` | explorer 與系統啟用路徑 | missing | 自建。目前啟動 `ShellAppRuntime.exe`。見 #24 | Store 應用啟動毫秒；未量測 |
| 80 | `ShellExecute` 與檔案關聯 | explorer 與系統 | partial | 沿用系統。已用 `ShellExecuteW` | 開啟已知類型的毫秒；未量測 |
| 81 | 開啟方式對話框 | 系統，explorer 不是 shell 時靠 `ShellAppRuntime.exe` | partial | 沿用系統 | 對話框出現毫秒；未量測 |
| 82 | IME 候選字視窗 | 系統輸入法；shell 不得擋住 | partial | 自建視窗樣式，不攔截 IME | 輸入到候選字出現；未量測 |
| 83 | Per-Monitor DPI | 系統；shell 必須自己處理 | partial | 自建 | 換 DPI 後版面正確；未量測 |
| 84 | 當機後退回 explorer | 我們的 guard | partial | 自建 | 退回完成毫秒；未量測 |
| 85 | UI Automation | explorer 提供 shell 的自動化樹 | missing | 自建 | 螢幕助讀能走到開始與工作列；未量測 |

## Microsoft 文件

- 工作列：[The Taskbar](https://learn.microsoft.com/en-us/windows/win32/shell/taskbar)
- 工作列擴充、Jump List、縮圖、進度、重疊：[Taskbar Extensions](https://learn.microsoft.com/en-us/windows/win32/shell/taskbar-extensions)
- `ITaskbarList3`：[ITaskbarList3](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-itaskbarlist3)
- AppBar：[Using Application Desktop Toolbars](https://learn.microsoft.com/en-us/windows/win32/shell/application-desktop-toolbars)
- ShellHook：[RegisterShellHookWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registershellhookwindow)
- 通知區：[Notifications and the Notification Area](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area)
- `Shell_NotifyIcon`：[Shell_NotifyIconW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw)
- Store 應用啟用：[IApplicationActivationManager](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-iapplicationactivationmanager)
- 應用通知：[App notifications overview](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/)
- 特殊資料夾與啟動、回收筒：[ShellSpecialFolderConstants](https://learn.microsoft.com/en-us/windows/win32/api/shldisp/ne-shldisp-shellspecialfolderconstants)
- 執行對話框：[Shell.FileRun](https://learn.microsoft.com/en-us/windows/win32/shell/shell)
- 快捷鍵：[Keyboard shortcuts in Windows](https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows)
- 貼齊：[Snap your windows](https://support.microsoft.com/en-us/windows/snap-your-windows-885a9b1e-a983-a3b1-16cd-c531795e6241)

## 誠實範圍

檔案總管完整取代是最大的一塊。現況是開始功能表或捷徑啟動原生 `explorer.exe` 開資料夾視窗，shell 仍是 rust-shell。這讓日常開檔可用，但還不是自有檔案總管，也不能算完成。

Windows 11 的開始、快速設定、通知中心，今日往往不在 `explorer.exe` 行程裡。取代 explorer 之後，這些表面仍要可用，而且要比原本的路徑更快。
