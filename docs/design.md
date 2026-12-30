# 設計方向

## 系統切分

`rust-shell-guard.exe` 是監督者，也是註冊的 shell。`rust-shell.exe` 負責桌面與工作列。兩者分開，對應 WinRust 把 rs-shell 與 topbar 拆開的做法。我們不沿用 WinRust 的 UI。

guard 用子程序結束狀態與 `Local\rust-shell-single` mutex 判斷存活。視窗還沒出現，不代表程序已死。

純邏輯放在 `rust-shell-core`，所以單元測試可在非 Windows 主機跑。Win32 呼叫留在兩個執行檔。

## 畫面

基礎是 Fluent 2 與 Windows token：Segoe UI Variable、淺色與深色、Per-Monitor V2 DPI、鍵盤操作。

外觀保持乾淨、留白足夠、顏色克制。半透明材質只放在功能層：開始功能表用 DWM 的 Acrylic 系統背景，工作列用 DWM 的 Mica 系統背景，失敗時退回不透明 Fluent 填色。桌面是內容層，保持不透明。

圓角依 Windows 11 規範：頂層視窗 8px，按鈕與列 4px。DWM 負責頂層圓角。搜尋與電源圖示用向量路徑畫，不依賴 Segoe Fluent Icons 字型。開始功能表高度跟內容走，上限 640。所有應用程式是獨立的 A-Z 捲動頁。工作列把開始、搜尋、工作檢視與圖示按鈕排成置中群組，不顯示視窗標題。開始標記是四格窗格，光學尺寸 20px。工作列與系統匣向量圖示共用 Fluent 2 regular 線寬，96 DPI 為 1.5px，依 DPI 縮放並反鋸齒。系統匣 Wi-Fi 是三道分開的弧加圓點，弧間在 100% 至少 1px。音量是喇叭加三道波。電池是外框、電量與電極。執行中的視窗在圖示下畫指示條，作用中較寬。時鐘在顯示桌面窄條左側，距該窄條 12px，並用本機時區與 `yyyy/MM/dd`。工作檢視送出 Win+Tab，顯示桌面送出 Win+D，不攔截這兩個快捷鍵。

繪圖效果走 `Windows.UI.Composition`，不走 DirectComposition。效果可關，並有 reduced-motion。開始功能表開關用 150ms 上滑與下滑；reduced-motion 時瞬間出現與消失。完整的模糊、dock 放大、hover glow 仍是 stub，但呼叫點已在 `EffectsLayer` 後面。

不要使用 Apple 商標、圖示或 SF 字型。

## 這個骨架還沒做完的部分

- 完整 UI Automation provider
- 高斯模糊效果圖
- dock 放大、hover glow、開始功能表滑入動畫
- 程式碼簽章
- 在 VM 取得實機截圖
