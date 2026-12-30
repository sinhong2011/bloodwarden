# Windows 發行

使用 PowerShell 7、Git 及已登入的 GitHub CLI。版本號採用三段數字。請同步更新 Cargo.toml、Cargo.lock 的 bloodwarden 版本、desktop/package.blood 和 extension/manifest.json，並撰寫 docs/releases/版本號.md。

1. 在 Windows 執行 README 內的測試。將版本、說明和程式碼一併提交到 main，推送到 origin。
2. 等待這個提交的 CI 完成。Windows runner 會檢查格式、Clippy、Rust、Blood 與擴充套件測試，建置兩個執行檔，封裝 Windows、獨立擴充套件及 SHA256SUMS.txt。Windows 套件包含從該提交匯出的原始碼和授權。成品保留 14 天。
3. 在乾淨的 main 工作目錄預演，再建立帶有發行說明的註解標籤。

```powershell
$version = (Get-Content extension/manifest.json -Raw | ConvertFrom-Json).version
./scripts/tag-release.ps1 -Version $version -DryRun
./scripts/tag-release.ps1 -Version $version
```

推送標籤會觸發 Release。流程驗證標籤、main 歷史、版本和成功的 CI，下載同一提交的成品，比對兩份壓縮檔的雜湊並檢查 ZIP，再以標籤說明建立 GitHub Release。若尚未建立發行且工作中斷，可在 Actions 的 Release 工作流程手動指定原標籤重試。成品已過期時，先重跑原 main 提交的 push CI。發行後的修正請使用新的版本號。

本機封裝需要 Node.js（CI 使用 24），以產生 Windows 套件內的離線文件站。解壓後請確認 `docsite/index.html` 與 `docsite/en/index.html` 能在離線環境開啟。請在乾淨的工作目錄執行 `./scripts/build.ps1 -Test` 和 `./scripts/package.ps1`。輸出在 dist/版本號 和 dist/upload-版本號。腳本會拒絕覆寫已有的輸出目錄。桌面和瀏覽器共用 `assets/bloodwarden.svg` 圖示。修改圖示時，使用 `@resvg/resvg-js` 2.6.2 執行 `node scripts/icons.cjs` 產生 ICO 與各尺寸 PNG。
