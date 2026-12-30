---
name: bloodwarden-verify
description: 驗證 Bloodwarden 桌面互動、重現 UI 問題或撰寫介面檢查報告時使用。以 Rust 測試、Blood 離屏操作及合成資料圖片記錄可重現的結果。
---

# 用合成資料驗證操作

先指定起始畫面、操作、預期結果與可核對的狀態。例如排序後核對選取項目的 ID，再確認原先顯示的密碼已隱藏。只驅動測試程式，不自動操作正式密碼管理器、真實帳戶、剪貼簿或 Windows Hello。不要擷取桌面、讀取私人保險庫或在報告放入機密。

## 選擇能證明結果的測試

在 Windows x64 的儲存庫根目錄使用 PowerShell 7，環境見 [建置說明](../../../README.zh-TW.md#建置與驗證)。依變更選擇命令。

```powershell
cargo test --release --locked --lib ui_cases -- --test-threads=1
./scripts/build.ps1 -Screens -Test
node --test tests/worker.test.cjs
```

- Rust 操作案例在 `tests/fixtures/ui_cases.rs`，適合檢查選取、草稿、取消與敏感值清除。
- `-Screens -Test` 會執行 Blood 原生測試，並在一般與窄版、深淺色組合下重播 `desktop/exercise.blood`。失敗時比對步驟編號與本次的 `.build/ui-tests/exercise-failure.png`。單一控制項可在 `desktop/interaction_tests.blood` 補測。
- Node 測試用於擴充功能的模擬請求。另需實機驗證的部分分開列出。

## 產生一張離屏圖片

若還沒建置目前版本的 `render-fixture.exe`，先執行 `./scripts/build.ps1 -Screens`。每次輸出到新目錄，避免覆寫前一張圖。

```powershell
$render = (Resolve-Path ./target/release/render-fixture.exe).Path
$out = New-Item -ItemType Directory -Path ".build/ui-tests/$([guid]::NewGuid())" -Force
$prior = $env:BLOODWARDEN_UI_FIXTURE
Push-Location -LiteralPath $out.FullName
try {
    $env:BLOODWARDEN_UI_FIXTURE = 'zh-light-compact-vault'
    & $render | Out-Host
    if ($LASTEXITCODE) { throw "Render failed ($LASTEXITCODE)" }
    Get-Item ./fixture.png
} finally {
    Pop-Location
    $env:BLOODWARDEN_UI_FIXTURE = $prior
}
```

可換用 `vault`、`zh-palette`、`zh-Hans-edit` 或 `light-compact-developer`。核對 [測試場景](../../../tests/fixtures/ui.rs) 與 [視窗模式](../../../src/blood/runtime.rs)。離屏圖片採 `.Instant`，無法證明轉場時間或操作路徑。

## 回報結果

實際檢視引用的圖片。記錄版本、模式、執行命令、測試數、操作、預期與觀察結果。用相同情境重跑修正，註明尚未驗證的環節。只分享已檢查過的合成畫面與必要摘要，略去私人路徑與原始紀錄。

參考 Zoes 的 [隔離驗證](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/.claude/skills/verify-zoes/SKILL.md) 與 [介面檢查報告](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/.agents/skills/ui-review-report/SKILL.md)。本專案的驗證範圍限上述測試環境。
