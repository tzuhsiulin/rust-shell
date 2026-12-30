# 提交與合併訊息

公開儲存庫的提交作者使用 `Chris Lin <8787555+tzuhsiulin@users.noreply.github.com>`。不要把個人主機名稱、個人帳號或私人信箱寫進 commit message、`Co-authored-by` trailer 或追蹤中的檔案。

## 本機 commit-msg hook

把 hook 裝到這個 clone：

```powershell
git config core.hooksPath scripts/hooks
```

也可以把 `scripts/hooks/commit-msg` 複製到 `.git/hooks/commit-msg`。

hook 與 CI 使用 `scripts/check_no_personal_identity.py`。它會檢查這次要提交的訊息，以及目前追蹤中的文字檔。

## CI

`.github/workflows/forbid-personal-identity.yml` 在每一次 pull request 與 push 執行。它檢查該範圍內的 commit message，以及追蹤中的檔案。

## Squash merge

squash merge 的訊息必須明確指定，不可直接沿用可能含有個人 `Co-authored-by` trailer 的預設串接內容。合併訊息只能使用公開 noreply 身分，不能帶個人主機名稱或私人信箱。
