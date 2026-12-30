# 開始使用 Bloodwarden
在 Windows 開啟第一個保險庫，找到需要的登入資料，再用快捷鍵鎖定。

![Bloodwarden 保險庫，左側可切換分類，中間列出項目，右側顯示所選登入資料。](../../../docs/screenshots/zh-vault.png)

## 啟動桌面程式

1. 在 [Bloodwarden 發行頁](https://github.com/sinhong2011/bloodwarden/releases)下載 Windows x64 壓縮檔與 `SHA256SUMS.txt`。核對對應檔名的雜湊值後，把整個壓縮檔解壓縮至專用資料夾。也可以[從原始碼建置](build.md)。
2. 開啟 `Bloodwarden.exe`，並將 `cw.exe` 留在同一個目錄中。設定[瀏覽器填入](browser.md)時，請使用壓縮檔中的 `extension` 資料夾。若自行建置，則使用專案根目錄下的 `extension`。

> ! 這是尚未簽署的預覽版。第一次操作請使用測試帳戶或保險庫副本。

## 開啟保險庫

- **本機檔案**　選擇 KeePass，開啟一份 `.kdbx` 副本。建議先用[唯讀模式](keepass.md)檢查項目。
- **雲端帳戶**　選擇當初註冊的 Bitwarden 區域，或輸入自架伺服器的網址，然後[登入帳戶](accounts.md)。

## 找到第一筆登入資料

按 **Ctrl+F**，輸入網站名稱。在清單中選取項目，核對右側的網站和使用者名稱。按 **Ctrl+K** 開啟[命令面板](palette.md)，試著輸入 `type:login`。按 **Esc** 回到原本的畫面。

## 離開前鎖定

按 **Ctrl+L** 鎖定所有保險庫。到 **設定 → 安全性** 調整閒置鎖定和剪貼簿清除時間。

> **從 Cwarden 升級**　請先結束舊程式。原本的設定和資料路徑會保留。若使用 Chrome 或 Edge，請重新[連接瀏覽器](browser.md)。
