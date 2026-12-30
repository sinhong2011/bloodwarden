---
name: bloodwarden-ui
description: 在 Bloodwarden 調整或重做 Blood 桌面畫面時使用。涵蓋快速比較版面、共用樣式、鍵盤與無障礙操作、Dracula 轉場及減少動態效果。
---

# 以一個操作驗證畫面

1. 先描述使用者從哪裡開始、要完成什麼、取消後回到哪裡。依 [合成資料驗證流程](../bloodwarden-verify/SKILL.md) 留下原畫面，記下必須保留的快捷鍵、篩選、焦點與唯讀限制。
2. 一輪處理一個問題。若方向未定，固定資料、語言和尺寸，比較兩種不同的操作方式，例如列內操作與選取後顯示工具列。以能否看懂下一步、鍵盤步數和窄版可用性選擇方案。只留下採用的實作。
3. 在相同條件下重跑，補看空清單、長名稱和快速取消。交代改動解決了哪一步的困難，附上前後差異。

## 沿用桌面元件

- 先看 [桌面分工](../../../desktop/README.md)。在 Rust 功能模組組合畫面，沿用 `src/blood/style.rs` 的 `Theme` 色彩、字級、間距與圓角，以及 `src/graphite.rs` 的面板。共用控制項在 `src/blood/`，Blood 繪製與語意在 `desktop/view.blood`。
- 列表用穩定的項目識別碼。圖示按鈕要有本地化的操作名稱，避免用密碼或欄位值當標籤。深淺色都要看得出鍵盤焦點、選取與錯誤，狀態搭配文字或圖示。
- 選單再按原按鈕可收起，按另一個按鈕一次就能切換。檢查 Esc、點外部、選取後的焦點。巢狀清單先捲動手勢開始的區域，到邊界再交給外層。

## 只讓狀態變化帶動轉場

沿用 [Dracula 動效](../../../docs/DRACULA.md)。面板 220 毫秒，控制項、導覽和彈出視窗 160 毫秒。搜尋輸入、計時更新不重播入場。需立即接受輸入時避免從全透明淡入。中斷、關閉或鎖定時立即移除舊內容。保留 `desktop/main.blood` 對系統偏好的處理，確認 `.Instant` 下仍能聚焦與操作。

## 參考來源

Zoes 的 [畫面迭代](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/.agents/skills/redesign-screen/SKILL.md) 與 [原型比較](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/.agents/skills/prototype/SKILL.md) 用於選方案，[互動設計](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/docs/DESIGN.md) 與 [動效取捨](https://github.com/usezoes/zoes/blob/505a81c67837c748f95fa46def265ebe3fd6eb87/.agents/skills/animate/SKILL.md) 用於檢查行為。時間與元件以 Bloodwarden 實作為準。
