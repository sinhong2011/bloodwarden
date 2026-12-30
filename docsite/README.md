# Bloodwarden 使用指南 · Documentation

[繁體中文網站](https://sinhong2011.github.io/bloodwarden/) · [English website](https://sinhong2011.github.io/bloodwarden/en/)

[開始使用](content/zh-TW/start.md) · [First steps](content/en/start.md) · [搜尋與命令面板](content/zh-TW/palette.md) · [Search and commands](content/en/palette.md)

從專案根目錄使用 Node.js 建置。CI 使用 Node.js 24，產生網站無須安裝套件。

Run these commands from the repository root. Open `dist/docsite/en/index.html` for English. No server or network connection is needed to read or search the guides.

```powershell
node docsite/build.mjs
node --test docsite/test.mjs
```

開啟 `dist/docsite/index.html` 閱讀繁體中文版。按 **Ctrl+K** 或 **/** 搜尋，使用方向鍵選擇，按 **Enter** 跳到段落。按 **Esc** 可關閉搜尋、圖片預覽或手機選單。Windows 封裝腳本會把同一份網站放入套件的 `docsite/` 目錄。若要單獨分享，請保留產生目錄內的所有檔案。

## 編寫與驗證

- 在 `content/zh-TW/`、`content/en/` 建立同名的 Markdown，將頁名與順序登記於 `build.mjs` 的 `groups`。首頁來源為 `start.md`。請勿直接編輯 `dist/`。
- 首行是 `#` 標題，下一行是摘要。使用 `##` 分段，每段文字、每個清單項目各佔一行。支援粗體、行內程式碼、程式碼區塊、相對路徑的指南連結與 HTTPS 連結。提示使用 `>`，警告使用 `> !`。
- 截圖僅用合成資料，放在 `docs/screenshots/` 並登記到 `build.mjs` 的 `media`。在來源中使用 `../../../docs/screenshots/` 相對路徑。建置後的圖片會與該語言的 Markdown 放在同一層。
- 每種語言都會產生可下載的 Markdown、`search.json` 和 `llms.txt`。HTML 內嵌同一份搜尋索引，離線也能搜尋。

### 選用的瀏覽器測試

以下 PowerShell 指令將 Playwright Core 安裝在忽略追蹤的測試目錄。首次安裝 Chromium 需要網路。測試以五種視窗尺寸開啟所有本機頁面，使用模擬剪貼簿驗證複製內容。

```powershell
New-Item -ItemType Directory -Force .build/docqa | Out-Null
pnpm --dir .build/docqa add --ignore-scripts playwright-core@1.55.0
$env:NODE_PATH = (Resolve-Path .build/docqa/node_modules).Path
node .build/docqa/node_modules/playwright-core/cli.js install chromium
node docsite/browser-check.cjs
```

## 發布至 GitHub Pages

合併至 `main` 的變更若涉及 `docsite/`、`docs/screenshots/`、`assets/bloodwarden.png` 或[文件站工作流程](../.github/workflows/pages.yml)，GitHub Actions 會先執行雙語測試，再發布 `dist/docsite/`。若要重新部署，請在 Actions 的 Documentation 工作流程選擇 `main` 並執行。Windows 套件中的文件保留在該版本建置時的內容。

## 專案技能

[介面設計](../.agents/skills/bloodwarden-ui/SKILL.md) · [桌面驗證](../.agents/skills/bloodwarden-verify/SKILL.md) · [雙語文件](../.agents/skills/bloodwarden-docs/SKILL.md)

文件站參考 [Zoes 的文件導覽與搜尋](https://github.com/usezoes/zoes/tree/505a81c67837c748f95fa46def265ebe3fd6eb87/packages/web/src/pages/docs)，配合 Bloodwarden 的 Windows 套件，以 Node.js 產生可直接開啟的靜態頁面。
