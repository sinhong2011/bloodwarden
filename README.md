# Cwarden for Windows

Cwarden 是 Windows x64 原生密碼管理器。介面使用 Rust、CPUI 及 [Winc](https://github.com/DEEIX-AI/Winc) 的 Day 和 Night 配色，模糊搜尋移植自 Winc 的快速開啟功能。Bitwarden 工作流程對照 [Triwarden](https://github.com/sinhong2011/triwarden)，本機檔案和金鑰檔流程參考 [Keyguard](https://github.com/AChep/keyguard-app)。這是尚未經過獨立安全審查的開發預覽版，請使用測試帳號或保險庫副本。

[下載 Windows x64 預覽版](https://github.com/sinhong2011/cwarden/releases/latest) · [發行流程](docs/RELEASING.md) · [Triwarden 功能對照](docs/PARITY.md)

解壓縮完整的 Windows 套件，執行 `Cwarden.exe`。套件未簽署，可用 `Get-FileHash` 比對發行頁的 SHA256SUMS.txt。切換語言請按 Ctrl+K，選擇「語言 / Language」，或在設定頁選擇 English 或繁體中文。部分底層錯誤訊息仍為原文。

## 命令面板、系統匣與 CLI

- 從其他應用程式按 **Ctrl+Alt+Shift+K**，或從系統匣選「命令面板」。獨立面板可搜尋所有已解鎖分頁的項目。在一般模式下使用 ↑ ↓ 選取，Enter 開啟，Esc 關閉。按 Ctrl+Enter 複製帳號、Alt+Enter 複製密碼、Ctrl+Shift+Enter 複製驗證碼。主視窗隱藏時，複製不會叫出主視窗。鎖定時不列出保險庫內容。編輯時保留草稿並限制動作。等候瀏覽器或 Windows Hello 確認時請先完成操作。
- 視窗內按 Ctrl+K 或點標題列的放大鏡。輸入「全域快捷鍵」或「Global shortcuts」即可自訂，未登入也能使用。亦可在設定頁選擇組合，每一列按「套用」儲存。顯示視窗、鎖定全部與複製新密碼的全域鍵預設停用。程式須保持執行，組合已被其他程式占用時會保留原設定。
- Ctrl+H 隱藏視窗，按系統匣圖示叫回。右鍵可同步、鎖定或結束。設定可選「關閉視窗時隱藏到系統匣」，預設關閉。隱藏後仍會自動鎖定。要立即鎖定請按 Ctrl+L。
- 將 cw.exe 和 Cwarden.exe 保留在同一目錄。用 `./cw.exe open` 啟動，或用 `./cw.exe open "D:\Vaults\Example.kdbx"` 在桌面開啟本機檔案。解鎖仍在視窗內完成。其他指令連線到同一路徑的執行個體。

| 指令 | 操作 |
| --- | --- |
| `cw status` | 以 JSON 顯示版本、視窗、系統匣、語言、分頁數和目前解鎖狀態 |
| `cw show`、`cw hide`、`cw palette` | 顯示、隱藏或開啟命令面板 |
| `cw sync`、`cw lock` | 要求同步目前保險庫、鎖定所有分頁 |
| `cw generate` | 離線產生密碼。可指定 `--length 32` 或改用 `--passphrase`、`--username`、`--pin`。輸出會留在終端機畫面和紀錄中。 |
| `cw help`、`cw version` | 指令說明和版本 |

## 從前景視窗自動填入

1. 解鎖保險庫後，點選其他程式的登入欄位，按 **Ctrl+Alt+Shift+F**。小面板只列登入帳號。用 ↑ ↓ 選擇，核對面板上的程式路徑或 HTTPS 來源，再按 Enter 或點選帳號。Esc 取消。即使只有一個符合項目也會等你選擇。
2. **Ctrl+Alt+Shift+K** 在可識別的登入欄位也能直接選帳號。符合的帳號會排在命令前面，也能輸入文字搜尋。認明「自動填入」及底部的「Enter 填入」。未辨識到欄位時 K 維持一般命令面板的開啟和複製操作。兩組全域鍵都可在「全域快捷鍵」改鍵或停用。
3. Windows 原生程式支援標準 Win32 或 WinForms 的單行文字欄，下一個 Tab 順序須為遮罩密碼欄。焦點在帳號時，Enter 填兩欄，Ctrl+Enter 只填帳號，Alt+Enter 只填密碼。焦點在密碼時，Enter 只填密碼。填入不使用剪貼簿，不送出表單。切換視窗、欄位失效或超過 30 秒後需重新叫出面板。不支援終端機、自繪欄位和任意按鍵序列。
4. 原生程式依執行檔名稱與登入項目名稱、網站主機比對，搜尋範圍包括已解鎖的其他分頁。可在「全域快捷鍵」勾選「依視窗標題推薦帳號」，預設關閉。此時標題含項目名稱也會提高排序。一般文字自訂欄位 `autotype` 可填 `off` 取消該項目的標題推薦，或用 `@{name} => password` 這類規則。只取箭頭左邊的文字、`{name}` 和 `{username}` 來排序，不會執行右邊的指令。名稱或標題無法證明程式身分，請核對實際路徑。
5. Chrome 和 Edge 需載入同版擴充套件。在已授權的 HTTPS 網站，點登入欄位或按 Alt+↓，等下拉清單出現後再按全域鍵。面板僅列目前保險庫符合該來源的帳號。選取後擴充套件須在 3 秒內回到同一份文件和表單取用一次。瀏覽器不使用標題比對，也不模擬鍵盤輸入。未授權網站可點擴充套件工具列按鈕，在小面板選帳號。

## 分頁與視窗

- 使用上方的加號或 Ctrl+T 開啟另一個 KeePass 檔案或線上帳號。點選分頁、按 Ctrl+1–9，或從左上角「所有保險庫」切換。清單會顯示完整路徑，方便區別同名檔案。有多個分頁時 Ctrl+W 會關閉目前分頁，並回到相鄰的保險庫。最後一個分頁會顯示鎖頭，按下鎖頭或 Ctrl+W 會鎖定並保留帳號、檔案路徑和本次的 Hello 解鎖設定。要離開帳號可選「關閉此保險庫並切換來源」。Ctrl+B 收合側欄。
- 搜尋、分類及選取位置會按分頁保留。離開時會隱藏已顯示的密碼並清理本次複製的剪貼簿內容。編輯或儲存期間請先完成或取消操作。關閉視窗或鎖定會捨棄未儲存的草稿。
- 未鎖定的分頁會在記憶體保留工作階段，各分頁預設閒置五分鐘後鎖定。Ctrl+L 鎖定全部。分頁不會在重新啟動後自動還原。瀏覽器只能要求目前分頁填入資料。
- 可拖動頂列空白區域，也可以雙擊切換最大化。Windows 標題顯示來源或檔名與編輯、唯讀或外部變更狀態。鎖定後會隱藏檔名。

## 使用本機 KeePass

1. 解壓縮整個發行包，執行 Cwarden.exe。選「KeePass」，開啟現有 .kdbx 或建立 KDBX 4.1。也可以把 .kdbx 拖到檔案總管中的 Cwarden.exe 上。這個模式不需要 Kiri、網路或 Bitwarden 帳號。
2. 輸入主密碼。若原檔使用金鑰檔，請同時選擇該檔案。現有檔案也支援只使用金鑰檔。新建檔案採用 Argon2id（64 MiB、3 次迭代、4 路平行，參考 [RFC 9106 第 4 節](https://www.rfc-editor.org/rfc/rfc9106.html#section-4)），編輯既有檔案會保留原來的 KDF 設定。建立新檔案必須設定主密碼，若另外選了金鑰檔，兩者都要保留。
3. 現有檔案預設唯讀。KDBX 3 僅供查閱，4.0 和 4.1 可選「允許編輯」。支援群組路徑、登入資料、筆記、最愛、密碼歷程和垃圾桶。驗證碼可讀取 otp 欄或原生 TimeOtp-Secret-Base32。原生 TimeOtp 需在 KeePass 端編輯。新筆記用 Cwarden.Type 欄位標記，最愛用 Favorite 標籤。
4. [keepass 0.18.9](https://docs.rs/keepass/0.18.9/keepass/) 的寫入功能仍屬實驗性。儲存會升級到 4.1。程式先加密到同目錄暫存檔，重新開啟比對讀取到的資料，並將原檔另存為帶隨機識別碼的 .bak.kdbx，再取代原檔。備份不會自動刪除。請另保留原始副本，未知外掛資料不保證完整保留。
5. 未支援舊版 .kdb 或硬體挑戰回應。

### 附件

- 側欄的「附件」或 `has:attachment` 可篩選有附件的項目，搜尋也涵蓋檔名。可在項目內查看檔名和大小，匯出時指定新檔名。請注意匯出的檔案沒有加密，程式不會自動開啟它。
- 允許編輯的 KDBX 4 可一次新增多個附件，合計上限 64 MiB。可重新命名和移除。更改會立即寫入 KDBX 並留下歷史版本，移除附件不會清除舊版和備份中的副本。

### 外部檔案同步

- 未鎖定的 KeePass 分頁約每三秒檢查檔案時間與大小，發現改動時會核對加密檔案的 SHA-256。即使中繼資料不變也會每分鐘核對一次。背景分頁有變動或讀取問題時會出現 ●，切回分頁時立即檢查。未編輯時會自動載入同一保險庫的更新。檔案暫時不可讀、主密碼有變或路徑指向不同保險庫時，程式會提示並停止覆寫，Ctrl+R 可手動重試。
- 有草稿時會暫停儲存。若其他程式修改的是其他項目，可選「保留草稿並同步」。同一筆資料衝突時不自動合併，請先保留需要的內容再選「放棄變更並重讀」。請避免在不同程式同時存檔。

## 解鎖與瀏覽器

- 登入後點右下角齒輪，可啟用 Windows Hello。第一次啟用和每次解鎖都需要 Windows 驗證。這項功能只在目前程式執行期間生效。鎖定時用 Windows CryptProtectMemory 在同一程序內保護解鎖資料。重新啟動、關閉分頁或權杖到期後，需要重新登入。KeePass 會重新讀取原檔及所需的金鑰檔。Bitwarden 離線副本仍須主密碼。
- 在齒輪頁啟用 Chrome 與 Edge 連線，將目前執行檔註冊為此使用者的 Native Messaging 主機。註冊資訊位於 HKCU 的 Chrome 和 Edge NativeMessagingHosts 及 %LOCALAPPDATA%\Cwarden\com.cwarden.bridge.json。可從同一按鈕停用。變更安裝路徑後需重新啟用。
- 前往 `chrome://extensions` 或 `edge://extensions` 開啟開發人員模式，選「載入未封裝項目」，指定發行包內的 [extension](extension) 資料夾。支援系統安裝在 C 槽 Program Files 或 Program Files (x86) 的 Chrome 和 Edge。擴充套件 ID 為 `cfpfkfdmecmlkcefnlmkfcpjdafnlcki`。
- 保持桌面程式解鎖，在 HTTPS 登入頁點擴充套件圖示。請在桌面核對完整網站與帳號，30 秒內選「填入」。支援頂層頁面單一可見密碼欄，網址必須符合 HTTPS 主機和連接埠。略過封存、垃圾桶及需要特殊網址比對規則的項目。填入後網頁可讀取內容，請自行確認送出。未使用剪貼簿，也不會自動送出表單。

### 欄位內填入與密碼提示

1. 先在桌面啟用瀏覽器連線，並載入本版擴充套件。到需要的 HTTPS 網站按右鍵，選「在此網站啟用欄位填入與儲存提示」，允許該網站的存取權。只應在信任的網站啟用。這會持續套用至該主機的 HTTPS 頁面，直到選擇「在此網站停用欄位填入與儲存提示」或撤銷權限。沒有啟用的網站仍可用工具列手動填入。
2. 保持桌面解鎖，點選表單中的帳號或目前密碼欄，或按 Alt+↓ 開啟下拉清單。核對網站後點帳號，或用 ↑ ↓ 選取、Enter 填入、Esc 收起。清單只顯示名稱和帳號，選取後才取回密碼。選取憑證只能使用一次，有效期 30 秒，限原網站、文件和保險庫。切換或鎖定保險庫會取消選取。需要在桌面確認時可選「桌面選擇」。填入後不會自動送出表單。
3. 啟用後，在該網站手動輸入密碼並送出符合條件的表單，擴充套件會將帳號及密碼透過本機 Native Messaging 交給 Cwarden 判斷是否提示。擴充套件不寫入磁碟、不會傳送到第三方。桌面確認前不寫入保險庫。視窗顯示的是提交嘗試，請先確認網站接受了操作。點「這次不要」、Esc、鎖定或等候 90 秒即可捨棄。
4. 比對目前保險庫中的 HTTPS 來源（含連接埠）和帳號。相同密碼不提示。已有帳號時可選擇要更新的項目，不會自動覆蓋。註冊兩次輸入的新密碼必須一致。變更密碼表單若沒有帳號，需標明 current-password 和 new-password，再從現有帳號手動選取。唯讀、鎖定、編輯中及正在處理其他請求的保險庫不接受儲存要求。
5. 支援頂層頁面的標準 HTML 表單和部分自訂登入按鈕。跨來源送出、iframe、無表單容器、分步登入及不明確的密碼欄位可能無法辨識。網站存取採用 [Chrome 選用權限](https://developer.chrome.com/docs/extensions/reference/api/permissions) 與[動態內容指令碼](https://developer.chrome.com/docs/extensions/reference/api/scripting)。

### 通行金鑰（Passkey）

1. 從舊版升級時，請先關閉舊版程式，在新版齒輪頁啟用瀏覽器連線，重新載入新版 extension 資料夾。新版需要右鍵選單權限。Passkey 可單次啟用，不需要開啟欄位存取權。
2. 開啟目標保險庫，在 HTTPS 網站的頂層頁面按右鍵，選「本頁使用 Cwarden 通行金鑰」，60 秒內點網站的建立或登入按鈕。每次選單操作只接收一次符合條件的請求。切換頁面後請重新啟用。
3. 在 Cwarden 核對完整來源、憑證網域和帳號。登入時可選取符合網站要求的金鑰，每次建立或簽署都需要 Windows Hello。這項驗證獨立於保險庫的 Hello 快速解鎖。網站只收到公開註冊資料或簽署結果，私鑰留在保險庫內。
4. 新金鑰先存成一筆登入項目，再回覆網站。請確認網站確實登記成功，若網站拒絕或逾時，可能留下未登記的項目。側欄「通行金鑰」或 `has:passkey` 可找出項目。移除前請先確認有其他登入方式並到網站撤銷登記。KDBX 歷程和備份可能仍含舊金鑰。

支援 [WebAuthn](https://www.w3.org/TR/webauthn-3/) 的 ES256 / P-256 與 none 證明格式、Bitwarden V1 和 V2 的 fido2Credentials，以及 KeePassXC 的 KPEX 欄位。每筆 KeePass 項目限一把。僅處理明確啟用後的標準網頁 API 呼叫。條件式登入、跨來源框架、PRF、企業證明和預先保存 API 參照的網站可能改用瀏覽器原生流程。未提供 Windows 系統層 Passkey 供應者或用 Passkey 解鎖 Bitwarden 帳戶的功能。

## Bitwarden 與 Vaultwarden

### 遠端附件

- 在可編輯個人項目的「附件」區新增、匯出、重新命名或移除。每次上傳一個檔案，上限 64 MiB，另受伺服器方案與配額限制。顯示的是加密後大小。使用獨立的檔案金鑰加密內容，檔名以項目金鑰加密。匯出只會建立新檔，請妥善保管明文。
- 共用項目只提供下載，離線副本只顯示附件清單。無獨立金鑰的舊版附件無法更名。若上傳或更名後伺服器未確認，請先按 Ctrl+R 核對結果。移除附件會直接向伺服器刪除檔案。

### 背景自動同步

- 預設每 30 秒檢查所有已解鎖線上分頁的伺服器修訂時間。首次檢查、版本變更時或距上次完整同步約 3 分鐘時會重新讀取保險庫。伺服器不提供修訂時間時改為每次完整同步。底列顯示檢查時間，齒輪頁可暫停本次執行的自動同步。
- 編輯、確認請求和手動操作時暫停目前分頁的背景更新。同步不延長閒置時間，鎖定後停止。連線失敗時保留原資料並延長重試間隔，可按 Ctrl+R 手動同步。權杖過期需重新登入。程式結束後不執行背景服務。

### Kiri 快速開始

1. 在 Windows 開啟 Kiri。用 PowerShell 進入專案目錄，執行 `./dev.ps1 Status` 檢查既有的 `triwarden-dev` 容器。
2. 開啟 `dist/0.7.0/Cwarden.exe` 或執行 `./dev.ps1 Run`。登入頁預設選取 Kiri 的 `http://127.0.0.1:18880`。請勿在開發環境輸入正式帳號。
3. 使用 Triwarden DevServer 的公開測試資料。電子郵件為 `usagi@chiikawarden.test` 或 `hachiware@chiikawarden.test`，預設測試密碼為 `chiikawa-dev-password`。若環境已修改密碼，請使用該環境的設定。
4. 登入後按 Ctrl+F 搜尋 `ghb`。選擇 GitHub 可複製密碼或動態驗證碼。按 Ctrl+N 可建立項目，Ctrl+S 可儲存，Esc 可取消。Ctrl+R 重新同步，Ctrl+L 鎖定。

開發腳本只連接 Docker 的 `kiri` context 與既有的 `triwarden-dev-vaultwarden-1` 容器，不重設資料、不更改 Docker 預設 context。若容器已停止，可執行 `./dev.ps1 Start`。建立全新環境時請先按相鄰 Triwarden 專案的 DevServer 說明部署及初始化測試帳號，並確保 Kiri 僅在 127.0.0.1:18880 轉送 80/tcp。

## 功能

- 密碼登入支援 PBKDF2、Argon2id、驗證器代碼與新裝置郵件代碼欄位。支援自架網址和 Bitwarden US、EU 端點。遠端必須使用 HTTPS。
- 個人項目支援登入資料、安全筆記、付款卡、身分資料、SSH 金鑰、銀行帳戶、駕照及護照。可新增、修改、加入最愛、封存、移至垃圾桶和還原。可新增資料夾及隱藏或明文自訂欄位。既有自訂欄位可檢視與複製。
- 可搜尋標題、帳號、主要網址、組織名稱，搭配 `type:login`、`type:note`、`type:card`、`type:identity`、`type:ssh`、`type:bank`、`type:license`、`type:passport`、`has:otp`、`is:favorite` 或 `#資料夾`。多個關鍵詞可分開匹配，例如 `git alex`。可用 `folder:"Home Office"`、`vault:personal`、`in:組織名`、`is:weak`、`is:reused`、`is:http`、`is:duplicate`、`is:old`、`is:expiring`、`is:breached`、`is:2fa` 或 `has:issue`。搜尋不比對密碼。
- 「密碼健檢」可按類別篩選，也可用 Ctrl+K 搜尋類別名稱。健檢分開分析各保險庫，略過封存和垃圾桶。除手動啟動的洩漏查詢外，所有比對均在本機完成。側欄數字只計入已洩漏、少於 12 字元、重用密碼或 HTTP 網址，每筆項目只計一次。`has:issue` 包含以上風險及下列提醒。
  - 按「檢查密碼洩漏」後先閱讀說明，再按「開始檢查」。程式只對目前保險庫有密碼的登入項目使用 [Have I Been Pwned Range API](https://haveibeenpwned.com/API/v3#PwnedPasswords)，每組 SHA-1 雜湊前五碼查一次，啟用 Add-Padding，在本機核對剩餘字元。服務可見 IP 和前綴。查詢可中止，已發出的請求可能仍會完成。失敗或取消時沿用上次完整結果，鎖定時清除。密碼變更後需重新查詢。 `is:breached` 只顯示已查到的項目，查無紀錄不代表安全。
  - `is:2fa` 找出支援一次性驗證碼但目前未儲存 TOTP 或 Passkey 的登入項目。這是依 [2fa.directory](https://api.2fa.directory/v3/totp.json) 內建快照和主要網址產生的提醒，無法得知服務端實際設定。點「設定指南」才會開啟外部網頁。維護者可用 Node 22 執行 `node scripts/totp-sites.cjs` 更新並審查網域與連結。
  - `is:duplicate` 找出同一組織或個人範圍內，主要網站主機與帳號相同的登入項目。比對忽略主機前綴 `www.`、帳號大小寫和首尾空白。同一組副本共用密碼只列為重複項目。若其他帳號或網站也使用該密碼，才另列為 `is:reused`。可在詳情頁查看同組項目。選擇要保留的項目，按「保留此筆並清理副本」，勾選要移至垃圾桶的副本並確認。如要合併，先在保留項目選擇來源旁的「合併欄位」。勾選要替換的名稱、帳號、網址、密碼或驗證碼，也可以附加筆記、加入最愛或複製自訂欄位。同名自訂欄位會另行編號。儲存後仍保留來源。可逐一勾選附件與可用的通行金鑰，並選擇補入目標尚未保存的歷史密碼。附件同名時另行編號，例 `file (2).bin`。KeePass 目標已有 KPEX 金鑰時不覆寫，Bitwarden 略過相同憑證 ID。合併不會向網站重新註冊金鑰。保留來源時，同一把金鑰可能出現兩次。KeePass 會備份並一次寫入，Bitwarden 會先重新比對伺服器資料，欄位與附件分開寫入，清理時逐筆移動，若中途失敗，請先同步確認。兩者都可以從垃圾桶還原。
  - 在 `is:reused` 選取一筆登入，按「引導更換密碼」，核對網站後開啟改密碼頁。若網站不支援專用頁面，請自行進入網站的帳戶設定。複製新密碼並在網站更換成功後，勾選確認並更新保險庫。若同組仍有重用項目，會接著顯示下一筆。每次開啟流程都會產生不同密碼，離開或鎖定前請確認已儲存。
  - `is:old` 顯示使用超過三年的密碼。Bitwarden 優先使用密碼變更日期，缺少時依序採用最近一次密碼歷程、項目建立日期。KeePass 使用最後修改日期，並向前追溯連續相同密碼的歷程。
  - `is:expiring` 顯示已過期或距到期不足 60 天的付款卡，按有效月份的最後一天計算。日期不完整時略過。
- 更改登入密碼時保留最近五筆加密歷程。驗證碼支援標準 TOTP URI 或 Base32 金鑰。密碼產生器可選擇字元種類和 8 到 128 位長度。亦可選 EFF 密碼片語、PIN、隨機使用者名稱、加號別名或自訂網域的信箱名稱。在產生器內複製後最多保留最近十筆，鎖定分頁時清除。
- 登入時可勾選儲存個人保險庫的加密副本。之後選取相同伺服器並輸入同一電子郵件，按「以主密碼離線開啟」即可唯讀查閱。離線無法檢查帳號撤銷狀態或同步新資料。未勾選時不會更新既有副本。可用離線按鈕旁的垃圾桶移除副本。

## 儲存與限制

- 使用 bitwarden-crypto 處理金鑰與欄位加解密。登入權杖只留在記憶體。裝置 ID 及選擇性離線副本放在 `%LOCALAPPDATA%\Cwarden`。副本包含 KDF 參數、受主密碼保護的使用者金鑰及加密後的個人資料。
- 預設閒置 5 分鐘或收到 Windows 睡眠通知時鎖定。可在設定調整閒置時間、睡眠鎖定和剪貼簿倒數。複製按鈕設定 Windows 剪貼簿排除標記，預設 30 秒後或鎖定時嘗試清除同一次複製的內容。第三方剪貼簿管理器仍可能留存副本。
- 支援既有 V1 與 V2 帳戶金鑰、V2 帳戶簽章驗證和版本化項目。未實作帳戶金鑰升級。共用項目只供線上查閱。要求再次驗證的項目、讀取權限不足的項目及無法解密的內容會略過並顯示數量。未知項目類型不提供編輯。
- 尚未實作 SSO、伺服器即時推播及 Triwarden 的本機 API 金鑰工具。已在隔離的 Edge 設定檔用本機模擬網站、臨時 KeePass 保險庫、Native Messaging 及實機 Windows Hello 驗證 Passkey 建立與登入。未測正式第三方網站、Bitwarden 雲端及兩步驟登入。執行檔未簽章。

## 建置與驗證

需要 Rust 1.93.0 MSVC、Visual Studio C++ Build Tools 與 Windows SDK。使用 rustup 時會讀取 rust-toolchain.toml。

```powershell
cargo build --release --locked
cargo fmt --check
cargo clippy --release --all-targets --locked -- -D warnings
cargo test --release --locked
node --test tests/worker.test.cjs
./dev.ps1 Test
```

最後一項會連接本機 Kiri，使用 Triwarden 的種子帳號。可透過環境變數 `TRIWARDEN_DEV_PASSWORD` 覆蓋開發密碼。測試建立帶隨機識別碼的專用項目並清除它們。CPUI 測試在無視窗環境模擬操作。另可安裝 Playwright 與 Chromium，建立 .build 目錄，在 PowerShell 設定 `$env:CWARDEN_INTEROP_TEST=1` 後執行 `cargo test --release --locked webauthn_roundtrip` 和 `node tests/passkey-browser.cjs`，以合成公開註冊及簽署資料驗證瀏覽器回應。

要實測原生填入，請在 PowerShell 7.4 以上執行 `./tests/build-autotype.ps1`，再執行 `./tests/autotype-windows.ps1`。請先確定全域填入鍵沒有被其他執行個體占用。依視窗提示選 Example，關閉表單即清除測試保險庫。

安裝 Playwright 與 Edge 後可執行 `node tests/fields-browser.cjs` 檢查欄位流程。此測試使用合成資料與模擬的桌面回覆。若要額外實測 Passkey，請將已啟用瀏覽器連線的 Cwarden 切到可寫入的**測試保險庫**，再執行 `node tests/edge-live.cjs`。此測試會新增一筆隨機測試 Passkey，需在桌面確認兩次並完成 Windows Hello。Edge 使用獨立設定檔及預授權的模擬網站，請勿使用正式資料。

專案採 GPL-3.0，來源與授權資訊見 LICENSE 和 NOTICE。
