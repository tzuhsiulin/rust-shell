# 提交與合併訊息

公開儲存庫在 `7d2e4a6` 之後的提交，作者與提交者都必須是 `Chris Lin <8787555+tzuhsiulin@users.noreply.github.com>`。不要把個人主機名稱、個人帳號或私人信箱寫進作者、提交者、commit message、`Co-authored-by` trailer 或追蹤中的檔案。

`7d2e4a6` 與更早的歷史維持原樣，檢查會略過那些提交的作者與提交者。不要改寫 `main`，也不要 force-push。

## 本機身分

在這個 clone 設定：

```powershell
git config user.name "Chris Lin"
git config user.email "8787555+tzuhsiulin@users.noreply.github.com"
```

提交前用下面指令確認作者與提交者：

```powershell
git log -1 --format="author %an <%ae>%ncommitter %cn <%ce>"
```

兩行都必須是 `Chris Lin <8787555+tzuhsiulin@users.noreply.github.com>`。

## 本機 commit-msg hook

把 hook 裝到這個 clone：

```powershell
git config core.hooksPath scripts/hooks
```

也可以把 `scripts/hooks/commit-msg` 複製到 `.git/hooks/commit-msg`。

hook 與 CI 使用 `scripts/check_no_personal_identity.py`。它會檢查這次要提交的訊息、目前的作者與提交者，以及目前追蹤中的文字檔。`7d2e4a6` 之後的提交若作者或提交者不是上述 noreply 身分，檢查會失敗。

## CI

`.github/workflows/forbid-personal-identity.yml` 在每一次 pull request 與 push 執行。它檢查該範圍內的 commit message、作者、提交者，以及追蹤中的檔案。pull request 檢查的是 PR head，不是 GitHub 為了 CI 產生的暫時 merge commit。如果 push 事件的 `before` SHA 在 rebase 後已不在歷史裡，掃描改查 HEAD 上、且不在基底分支上的 commit，不會因為找不到舊 SHA 就失敗。

## 合併到 main

GitHub 的 squash merge、merge commit 與 rebase merge 會由 GitHub 寫入提交者，常見結果是 `GitHub <noreply@github.com>`，作者也可能不是上述 noreply 身分。在能保證落地前作者與提交者都已是 noreply 身分之前，不要用 GitHub 的合併按鈕。

保證作法：

1. PR head 必須以目前的 `main` 為基底，且 CI 已通過。
2. 在本機用 noreply 身分建立落地提交，訊息不可含個人 `Co-authored-by` trailer。
3. 用 `git log -1 --format` 確認作者、提交者與訊息。
4. 把這個已驗證的提交 fast-forward push 到 `main`。不可 force-push。
5. 落地後再跑一次 `git log -1 --format`，確認 `main` 頂端的作者與提交者仍是 noreply 身分。

若本機無法用該身分提交，或無法 fast-forward push 到 `main`，先停下來，不要改用 GitHub squash merge。
