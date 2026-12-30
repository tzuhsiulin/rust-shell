# 擁有者準備事項

這些步驟要在實體機上由你完成。雲端代理不能操作那台電腦，也不能更換它的 shell。實體機名稱不要寫進 git。

## 1. 重新登入

你的帳戶已加入 Hyper-V Administrators。這個權限要等你重新登入後才生效。

## 2. 在 VM 安裝 Windows 11

VM 名稱必須是 `RustShellTest`。

1. 用你下載的 Windows 11 ISO 安裝 Windows 11 Pro。
2. 確認 VM 為 Gen2，並開啟 vTPM、Secure Boot 與 Guest Service Interface。
3. 關閉自動檢查點。檢查點類型用 Standard。

## 3. 建立測試帳戶與自動登入

1. 在 VM 內建立本機帳戶 `shelltest`。
2. 讓 `shelltest` 能寫入 `C:\Program Files\rust-shell`。測試期間可把它加成該 VM 的系統管理員。
3. 設定 `shelltest` 自動登入，這樣重開 VM 後測試腳本才進得了桌面。
4. 用 `shelltest` 登入一次，讓使用者 hive 載入。

## 4. 保存認證檔

把 `shelltest` 的認證存成 DPAPI `Export-Clixml` 檔。腳本用 `$env:USERPROFILE` 與 `Join-Path` 組成路徑：

`Join-Path $env:USERPROFILE 'HyperV\RustShellTest\shelltest.cred.xml'`

腳本用 `Import-Clixml` 讀取。不要把密碼寫進 repo，也不要印出密碼。若檔案不存在，腳本會改用 `Get-Credential`。

把實體機電腦名稱寫進未追蹤檔 `scripts/vm/local.protected-hosts.txt`，或設環境變數 `RUSTSHELL_PROTECTED_HOSTS`。範本是 `scripts/vm/local.protected-hosts.txt.example`。不要把真實電腦名稱提交進 git。

## 5. 建立檢查點

在 Windows 裝好、測試帳戶可自動登入之後，建立檢查點 `clean-baseline`。測試腳本結束時會還原這個檢查點。

## 6. 輸入法

在 VM 安裝注音與微軟拼音。第一次 VM 測試要實際輸入，確認候選字視窗出現。

## 7. 雲端做不到、要你處理的事

這些項目需要你的電腦、VM、認證或付費資源。雲端不會做。

1. 不要在實體機更換 shell。
2. 重新登入，讓 Hyper-V Administrators 生效。
3. 在 VM `RustShellTest` 跑 `scripts/vm/Invoke-RustShellVmTest.ps1`，留下截圖。
4. 在 VM 用注音與微軟拼音輸入，確認候選字視窗。
5. 若 `shelltest.cred.xml` 不存在，用 `Get-Credential` 建立 DPAPI 認證檔。
6. 對外發布前購買或準備程式碼簽章憑證。未簽章是已知風險。
7. 混合 DPI 要另接第二螢幕後再測。
8. 在 VM 截開始功能表與工作列，確認真實 exe/lnk 圖示出現。主機預覽只能用字母徽章。
