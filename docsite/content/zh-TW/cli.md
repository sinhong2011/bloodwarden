# 在 PowerShell 使用 cw
查詢桌面程式的狀態、開啟命令面板，或從已解鎖的保險庫讀取單一欄位。

## 設定指令

將 `cw.exe` 和 `Bloodwarden.exe` 放在同一個專用資料夾。在該資料夾開啟 PowerShell，執行 `.\cw.exe install`，將資料夾加入使用者的 PATH。開啟新的終端機後執行 `cw version`。日後若要從 PATH 移除此路徑，可執行 `cw uninstall`。

## 連接桌面程式

啟動 Bloodwarden，在 **設定 → 開發者** 啟用 **接受 cw 桌面指令**。執行 `cw status` 可查看已解鎖的分頁數量，執行 `cw palette` 可開啟[命令面板](palette.md)。

## 讀取使用者名稱

需要讀取資料時才啟用 **允許 cw list、get 和 code**。先解鎖保險庫，將下列範例中的 `Example` 換成項目名稱。

```powershell
cw list Example
cw get "Example" --field username
```

每次讀取都請先確認呼叫程式與請求內容，再用 Windows Hello 核准。按 **Esc** 可拒絕請求。若符合的項目有多筆，請改用清單中的項目 ID。

> ! 省略 `--field` 時，`cw get` 會輸出密碼。明文結果可能留在終端機紀錄中，指令參數也請避免填入機密。
