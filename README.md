# rust-shell

用 Rust + windows-rs 開發的 Windows 殼層（取代 explorer.exe）實驗專案。

- 目標（MVP）：可取代 explorer 作為 shell 啟動、基本桌面、簡單工作列
- 保護機制：shell 掛掉時自動退回 explorer
- 所有實際 shell 替換測試只在 Hyper-V 虛擬機（RustShellTest）裡進行，不改實體機
