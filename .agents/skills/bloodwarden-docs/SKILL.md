---
name: bloodwarden-docs
description: 新增、翻譯或檢查 Bloodwarden 雙語文件網站時使用。涵蓋繁體中文與英文 Markdown 配對、介面用語、導覽與搜尋，以及離線靜態網站驗證。
---

# 讓兩種語言都能完成同一件事

1. 從操作結果定義一篇指南。核對 [繁中說明](../../../README.zh-TW.md)、[英文說明](../../../README.md)、`src/lang.rs` 和實際功能模組。區分目前原始碼、已發行版本與實機驗證範圍。
2. 在 `docsite/content/zh-TW/` 和 `docsite/content/en/` 使用相同的 Markdown 檔名。兩版的前置條件、步驟順序、限制及警告一致，按各自介面的按鈕名稱撰寫。範例只用虛構資料。
3. 以一個 `#` 標題和一行摘要開頭，用 `##` 分段。步驟每行一項，按鈕用粗體，命令用行內程式碼或程式碼區塊。提示用 `>`，涉及明文、覆寫或資料遺失時，在相關操作旁用單行 `> !` 警告。
4. 站內連結採 `[開始使用](start.md)` 之類的相對路徑。新增頁面要核對導覽順序、語言切換與搜尋結果。改版面時調整共用範本，保留鍵盤焦點、窄版可讀性與減少動態效果的偏好。

## 在本機檢查

從儲存庫根目錄執行以下命令。

```powershell
node docsite/build.mjs
node --test docsite/test.mjs
```

離線開啟 `dist/docsite/index.html`。從導覽進入修改頁面，切換語言，分別搜尋兩種語言的關鍵字。檢查頁內連結、返回操作與窄版的長指令。回報測試結果及未檢查的項目。修改來源後重新產生靜態檔即可，無須部署。

參考 Zoes 的 [共用導覽](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/packages/web/src/pages/docs/_nav.js)、[文章結構](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/packages/web/src/layouts/Docs.astro) 與 [分段搜尋](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/packages/web/src/pages/docs/search.json.js)。Bloodwarden 以成對的 Markdown 作為來源，產物可獨立離線閱讀。
