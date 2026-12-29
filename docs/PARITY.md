# Bloodwarden 與 Triwarden 的功能對照

比對基準為 [Triwarden 83941f4](https://github.com/sinhong2011/triwarden/tree/83941f481300ac3255f3e7d95d5ced5351a3d4f9)。下表以使用者操作分類，列出已找到的差異。尚未逐項完成互通測試。表內 Swift 檔名對應上游 App/Sources、CLI 或 Packages/VaultCore/Sources。

| 工作流程 | Windows 現有操作 | 仍有差異或待驗證 | Triwarden 參照 |
| --- | --- | --- | --- |
| 帳號登入 | Kiri、US、EU、自架、驗證碼、裝置信件、離線副本、V1/V2 | SSO、登入核准、雲端實測、金鑰升級 | LoginView、WebAuthentication、AccountKeys、VaultV2 |
| 多保險庫 | 分頁、切換、鎖定全部、閒置鎖定、Hello、KeePass | 個別帳號鎖定策略、一次解鎖多個帳號、PIN、逾時登出 | AccountSession、UnlockView |
| 項目 | 八種個人項目、新增、修改、歷程、最愛、封存、垃圾桶 | 複製為新項目、重新驗證、批次移動與復原、完整日期歷程 | VaultView、EditItemSheet、CipherEditor |
| 組織 | 可讀取可解密的共用項目，按組織篩選 | 集合樹、共用寫入、管理和事件紀錄 | OrganizationViews、FolderTree、EventLogView |
| 同步 | 遠端背景輪詢、手動同步、本機變更偵測和草稿衝突處理 | WebSocket 即時通知和細粒度同步 | LiveSync、SyncBatch |
| 附件 | KeePass 和 Bitwarden 增刪、更名及匯出 | 遠端原位替換、組織寫入 | AttachmentFiles |
| 搜尋 | 多詞模糊搜尋、類型、資料夾、組織、附件、OTP、Passkey、健檢，面板跨分頁 | 持久篩選標籤、自動完成、主清單跨帳號合併 | VaultSearch、SearchFilters、QuickSearch |
| 命令面板 | 全域鍵、Ctrl+K 和標題列共用獨立浮窗、項目跳轉和欄位複製、保留草稿、前景帳號排序和直接填入、以查詢預填登入草稿、指定新增類型、`>` 只列命令、`#` 子樹與 `@` 帳戶及 `type:` 類型組合篩選與補全、密碼和片語產生及建立登入草稿、面板內解鎖、Tab 或 → 項目操作和放大密碼 | 選擇定位、全部設定入口、SSH 連線 | CommandPalette、PaletteSearch、PaletteSettings |
| 快捷鍵和系統匣 | 自訂面板、填入、顯示、鎖定、產生密碼快捷鍵、右鍵原生選單、左鍵解鎖與搜尋、最愛、即時 OTP、最近修改和常用操作、前景網站匹配與填入、儲存和更新提示、SSH Agent 狀態與簽署核准 | 網站匹配需要有效的擴充套件欄位選單 | KeyboardShortcutsView、MenuBarExtraView |
| 鍵盤自動輸入 | Win32 和 WinForms 遮罩欄位、依前景程式或選用標題排序、單欄和雙欄填入 | 自繪欄位、完整標題規則與動作序列、終端機、SSH 連線、自動提交 | AutoType、ForegroundContext、WindowTitleRules |
| 網站比對 | 多 URI、預設同源、基礎網域、主機、精確、前綴、正規表示式及永不比對，選取憑證綁定頁面 | 等價網域 | DomainRules、URIMatch、EquivalentDomainsView |
| 瀏覽器 | Chrome、Edge 欄位清單、浮動面板選帳號、工具列填入、儲存及更新確認 | Firefox 及其他瀏覽器、全庫綁定網站、註冊建議、填入後複製 OTP、分步登入 | BrowserExtension、LoginSaveDecision、BrowserLoginPrefill |
| Passkey 和 OTP | 擴充套件單次啟用、Windows Hello、ES256、KPEX、TOTP | Windows 系統供應者、條件式 UI、QR 掃描、帳戶無密碼登入 | AutoFill、Passkey、OTPViews、QRScanner |
| 產生器 | 密碼、EFF 片語、PIN、帳號、加號別名、自有網域、記憶體內最近複製 | SSH 金鑰生成、跨重啟的加密歷程 | GeneratorView、PasswordGenerator、GeneratorHistory |
| 健檢 | 短密碼、跨帳號重用、HTTP 網址、重複登入、舊密碼、付款卡到期、分類篩選、命令面板與同組項目跳轉、手動 HIBP 前綴查詢、離線兩步驟提醒與設定指南、選取副本移至垃圾桶、逐欄合併、附件與通行金鑰複製、密碼歷程去重、引導更換與重用群組接續處理 | KPEX 單一金鑰限制、線上更新網站清單 | Watchtower、PwnedPasswords |
| 帳戶安全 | 登入、鎖定、Hello | 指紋片語、裝置、變更 KDF 或主密碼、管理兩步驟、復原碼、緊急聯絡人 | AccountSecurityView、EmergencyAccessView |
| 隱私 | 剪貼簿倒數、閒置及睡眠鎖定、隱藏視窗 | 螢幕分享保護、依帳號套用策略、無障礙與螢幕閱讀器完整驗證 | CaptureShield、AssistiveTech、Preferences |
| Send | 文字和檔案分享、連結管理 | 項目分享、正式雲端互通驗證 | SendView、SendCrypto |
| 匯入及匯出 | 原生 KeePass 開啟、編輯、附件與備份，個人保險庫 Bitwarden JSON/CSV | 跨保險庫轉換、其他廠商、Credential Exchange | ImportExportView、ImportFormats、KeePassExport |
| SSH Agent | Windows OpenSSH 命名管道、目前帳戶公開金鑰清單、Windows Hello 逐次核准、Ed25519 與 RSA SHA-512 的 SSH 登入和 Git SSHSIG 簽署 | 跨帳戶同時列出 SSH 金鑰、永久授權、RSA 遠端登入互通測試 | SSHAgent、SSHAgentService |
| CLI 與工具 | cw open、status、show、hide、palette、sync、lock、generate、version、run --profile，PowerShell 工作階段捷徑、永久使用者 PATH 安裝、需 Hello 核准的 list/get/code | 瀏覽器安裝、終端機原地執行與串流輸出 | CLI/main.swift、CLIBridge、SecretsAgent、ToolsBrowserSelfTest |
| Secrets 與開發者 | 跨帳戶混合綁定、工具偵測、.env 匯入、API 金鑰安全筆記、新增與更新、密碼或隱藏欄位多重綁定、DPAPI 本機設定、執行檔指紋、Windows Hello、限時授權與撤銷、主視窗狀態、工作階段紀錄 | 獨立螢幕頂端狀態列 | SecretsSettings、SettingsView、APIKeyTemplate、SecretsController |
| 自架服務 | 自訂伺服器 URL 和系統信任鏈 | 專用憑證和自訂請求標頭 | ServerTrust、ServerEnvironment |
| 外觀與語系 | Blood 原生介面、亮暗外觀、繁中與英文、Bloodwarden 圖示和 Windows 標題 | 其他語言、剩餘錯誤訊息、減少動態與透明度、開機啟動、網站圖示 | SettingsView、Motion、IconStore |
| 發行 | Windows CI、註解標籤、ZIP、擴充套件、來源碼與校驗值 | Windows 簽章、更新程式、商店發行 | Updater、docs/RELEASING.md |

## 驗證方式

- 本機 Kiri、KeePass 測試副本和 Blood 介面測試依 README 執行。遠端伺服器與真實帳號的結果須分開記錄。
- 測試全域鍵先以 `cw status` 確認 hotkeys，隱藏主視窗後叫出面板。開啟時 floating 應為 true、visible 應維持 false。Esc、第二次觸發或焦點離開後面板應收起。另測試鎖定、編輯中、重複綁定及重啟後的偏好。
- 每次更新上游版本，重新核對 README、App/Sources/PaletteSettings.swift、CLI/main.swift、BrowserExtension 和各資料格式，更新有變動的列及測試。
