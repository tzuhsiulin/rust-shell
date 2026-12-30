# 專案基準

## 不可退讓的目標

rust-shell 必須取代 `explorer.exe` 作為 shell 的**全部**功能。每一項功能都要比 explorer 的對應功能更快、更輕，或在該功能自己的指標上更好。

一項功能只有在實測贏過 explorer 的同一指標之後，才算完成。沒有量到的數字一律標「未量測」。不編造數字。

對照表見 [`docs/explorer-parity.md`](explorer-parity.md)。比較量測見 [`docs/explorer-compare-results.md`](explorer-compare-results.md)。

## 現況

目前的 rust-shell 提供底層桌面、桌布、AppBar 工作列、開始功能表、視窗按鈕、時鐘、系統匣圖示，以及 guard 退回 explorer。檔案總管視窗仍呼叫原生 `explorer.exe`，但 shell 行程不是 explorer。

許多 explorer 功能還沒做，或只做了一部分。在比較量測證明優於 explorer 之前，已做出的項目也只算部分完成。

## 測試界線

只在 Hyper-V VM `RustShellTest` 更換 shell。不要在實體機更換 shell。雲端環境跑不了這台 VM 時，VM 證明維持 pending。

## 文件語言

使用者看的文件用繁體中文。
