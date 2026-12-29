//! Interface strings only. Never translate user-entered names or vault contents.
use std::sync::atomic::{AtomicBool, Ordering};
static ENGLISH: AtomicBool = AtomicBool::new(false);
pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
pub fn set(en: bool) {
    ENGLISH.store(en, Ordering::Relaxed)
}
pub fn tr(value: &str) -> &str {
    if !english() {
        return value;
    }
    match value {
        "匯入完成" => "Import complete",
        "帳戶" => "Accounts",
        "安全性" => "Security",
        "快捷鍵" => "Shortcuts",
        "開發者" => "Developer",
        "授權條款" => "License",
        "關於" => "About",
        "保險庫鎖定" => "Vault lock",
        "桌面行為" => "Desktop behavior",
        "桌面指令" => "Desktop commands",
        "目前的保險庫" => "Current vault",
        "視窗快捷鍵" => "Window shortcuts",
        "關閉設定" => "Close settings",
        "來源程式碼" => "Source code",
        "鎖定全部保險庫" => "Lock all vaults",
        "同步設定" => "Sync settings",
        "已拒絕" => "Denied",
        "已核准" => "Approved",
        "無法讀取本機設定" => "Cannot read local settings.",
        "無法儲存本機設定" => "Cannot save local settings.",
        "程式檔案無效" => "Invalid executable.",
        "捷徑名稱已使用" => "Shortcut already exists.",
        "請輸入英數字、底線或連字號組成的捷徑名稱" => {
            "Use 1–48 letters, digits, underscores or hyphens."
        }
        "請指定本機 EXE 和工作目錄的完整路徑" => {
            "Choose a local executable and working directory using absolute paths."
        }
        "參數無效" => "Invalid arguments.",
        "請選擇金鑰" => "Select a key.",
        "請使用不重複的金鑰變數，例如 API_KEY 或 SERVICE_TOKEN" => {
            "Use unique variables ending in KEY, TOKEN, SECRET, PASSWORD or CREDENTIALS, such as API_KEY."
        }
        "金鑰欄位無法使用" => "Choose an available credential field.",
        "驗證、同步或程式檢查失敗" => "Verification, refresh or launch failed.",
        "程式已變更或停用，請重新檢查並儲存" => {
            "Program changed or disabled. Review and save again."
        }
        "移除" => "Remove",
        "一般" => "General",
        "瀏覽器" => "Browser",
        "新增登入資料" => "New Login",
        "新增安全筆記" => "New Secure Note",
        "新增付款卡" => "New Card",
        "新增身分資料" => "New Identity",
        "新增 SSH 金鑰" => "New SSH Key",
        "新增銀行帳戶" => "New Bank Account",
        "新增駕照" => "New Driver’s License",
        "新增護照" => "New Passport",
        "新增分享連結" => "New Send",
        "在此新增項目" => "New Item Here",
        "新增最愛項目" => "New Favorite",
        "在此搜尋" => "Search Here",
        "複製資料夾路徑" => "Copy Folder Path",
        "新增子資料夾" => "New Subfolder",
        "重新命名資料夾" => "Rename Folder",
        "刪除空資料夾" => "Delete Empty Folder",
        "找不到資料夾" => "Folder not found",
        "資料夾已存在" => "Folder already exists",
        "資料夾包含子資料夾" => "Folder has subfolders",
        "資料夾已變更或非空" => "Folder changed or is not empty",
        "最近使用" => "Recent",
        "從最近使用移除" => "Remove from recent",
        "無法更新最近使用清單" => "Could not update recent accounts",
        "編輯項目" => "Edit item",
        "新增資料夾" => "New folder",
        "所有項目" => "All items",
        "我的最愛" => "Favorites",
        "通行金鑰" => "Passkeys",
        "附件" => "Attachments",
        "動態驗證碼" => "Verification codes",
        "密碼健檢" => "Password health",
        "密碼產生器" => "Generator",
        "解鎖與瀏覽器" => "Settings",
        "垃圾桶" => "Trash",
        "封存" => "Archive",
        "共用保險庫" => "Shared vault",
        "個人保險庫" => "Personal vault",
        "開啟保險庫" => "Open vault",
        "登入或選擇檔案" => "Sign in or choose a file",
        "切換側欄  Ctrl+B" => "Toggle sidebar  Ctrl+B",
        "所有保險庫" => "All vaults",
        "鎖定保險庫" => "Lock vault",
        "關閉分頁" => "Close tab",
        "鎖定並保留此保險庫  Ctrl+W" => "Lock and keep this vault  Ctrl+W",
        "關閉分頁  Ctrl+W" => "Close tab  Ctrl+W",
        "開啟另一個保險庫  Ctrl+T" => "Open another vault  Ctrl+T",
        "選擇保險庫" => "Choose vault",
        "最小化" => "Minimize",
        "還原視窗" => "Restore window",
        "最大化" => "Maximize",
        "關閉視窗" => "Close window",
        "開啟另一個保險庫" => "Open another vault",
        "返回" => "Back",
        "解鎖" => "Unlock",
        "切換" => "Switch",
        "關閉保險庫" => "Close vault",
        "Ctrl+1–9 切換分頁     Ctrl+L 鎖定全部     閒置 5 分鐘自動鎖定" => {
            "Ctrl+1–9 Switch tabs     Ctrl+L Lock all     Auto-lock after 5 minutes"
        }
        "處理中" => "Working",
        "正在等待檔案更新" => "Waiting for file changes",
        "自動同步" => "Auto-sync",
        "自動同步已暫停" => "Auto-sync paused",
        "同步中" => "Syncing",
        "同步失敗 · 將重試" => "Sync failed · Retrying",
        "編輯中 · 暫停同步" => "Editing · Sync paused",
        "每 30 秒檢查伺服器版本" => "Check the server every 30 seconds",
        "唯讀" => "Read-only",
        "解鎖與瀏覽器設定" => "Settings",
        "鎖定全部  Ctrl+L" => "Lock all  Ctrl+L",
        "保險庫已鎖定" => "Vault locked",
        "檔案無法存取，正在等待重新連線" => "File unavailable. Waiting to reconnect",
        "檔案檢查中斷" => "File check interrupted",
        "已鎖定  —  Bloodwarden" => "Locked  —  Bloodwarden",
        "確認儲存密碼  —  Bloodwarden" => "Confirm save  —  Bloodwarden",
        "確認通行金鑰  —  Bloodwarden" => "Confirm passkey  —  Bloodwarden",
        "確認自動填入  —  Bloodwarden" => "Confirm autofill  —  Bloodwarden",
        "開啟保險庫  —  Bloodwarden" => "Open vault  —  Bloodwarden",
        " · 外部變更" => " · File changed",
        " · 編輯中" => " · Editing",
        " · 唯讀" => " · Read-only",
        "自架伺服器" => "Self-hosted",
        "保險庫來源" => "Vault source",
        "本機檔案" => "Local files",
        "線上帳戶" => "Online accounts",
        "開發環境" => "Development",
        "伺服器" => "Server",
        "美國" => "US",
        "歐洲" => "EU",
        "自架" => "Custom",
        "解鎖後繼續使用" => "Unlock to continue",
        "本機 KDBX 檔案" => "Local KDBX file",
        "Vaultwarden 本機測試環境" => "Local Vaultwarden test server",
        "Bitwarden 或 Vaultwarden" => "Bitwarden or Vaultwarden",
        "登入 Bitwarden 保險庫" => "Sign in to Bitwarden",
        "伺服器網址" => "Server URL",
        "本機開發專用  ·  127.0.0.1:18880" => "Local development only  ·  127.0.0.1:18880",
        "電子郵件" => "Email",
        "輸入 Kiri 測試帳號" => "Kiri test account",
        "KeePass · 本機檔案" => "KeePass · Local file",
        "使用 Windows Hello 解鎖" => "Unlock with Windows Hello",
        "主密碼" => "Master password",
        "確認主密碼" => "Confirm master password",
        "允許編輯 KDBX 4（實驗性）" => "Allow editing KDBX 4 (experimental)",
        "每次儲存會備份原檔，並將格式更新為 KDBX 4.1。" => {
            "Each save backs up the original and updates to KDBX 4.1."
        }
        "驗證碼（選填）" => "Verification code (optional)",
        "驗證碼" => "Code",
        "裝置驗證碼" => "Device verification code",
        "更多操作" => "More actions",
        "6 位數驗證碼" => "6-digit code",
        "驗證器" => "Authenticator",
        "新裝置郵件" => "Device email",
        "儲存或更新個人保險庫的加密離線副本" => {
            "Keep an encrypted offline copy of my personal vault"
        }
        "建立 KeePass 保險庫" => "Create KeePass vault",
        "開啟 KeePass" => "Open KeePass",
        "重新登入" => "Sign in again",
        "登入" => "Sign in",
        "以主密碼離線開啟（唯讀）" => "Open offline with master password (read-only)",
        "刪除此裝置的離線副本" => "Delete local offline copy",
        "已移除本機副本" => "Local copy removed",
        "無法移除本機副本" => "Could not remove local copy",
        "關閉此保險庫並切換來源" => "Close this vault and switch source",
        "閒置 5 分鐘後鎖定  ·  剪貼簿保留 30 秒" => {
            "Auto-lock in 5 minutes  ·  Clipboard clears in 30 seconds"
        }
        "已設定" => "Configured",
        "重新同步  Ctrl+R" => "Sync  Ctrl+R",
        "外部檔案已變更。草稿仍在，已暫停儲存。" => {
            "File changed outside Bloodwarden. Draft preserved, saving paused."
        }
        "外部檔案已變更，正在重新載入。" => "File changed. Reloading…",
        "保留草稿並同步" => "Keep draft and sync",
        "放棄變更並重讀" => "Discard draft and reload",
        "重試" => "Retry",
        "關閉提示" => "Dismiss",
        "正在查閱個人保險庫的離線副本。鎖定後重新登入即可同步。" => {
            "Viewing your offline personal vault. Lock and sign in again to sync."
        }
        "無法更新離線副本，請檢查本機儲存空間。" => {
            "Could not update the offline copy. Check free disk space."
        }
        "資料夾名稱" => "Folder name",
        "建立" => "Create",
        "取消" => "Cancel",
        "啟用後，鎖定時可用 Windows 的臉部、指紋或 PIN 驗證，重新開啟保險庫。關閉程式或登入過期後，請重新輸入主密碼。" => {
            "Use your face, fingerprint or PIN to unlock this vault until you exit or the session expires."
        }
        "停用 Windows Hello" => "Disable Windows Hello",
        "啟用 Windows Hello" => "Enable Windows Hello",
        "請先連線登入以啟用此功能" => "Sign in online to enable this feature",
        "瀏覽器自動填入與通行金鑰" => "Browser autofill and passkeys",
        "先載入擴充套件，再從 HTTPS 網站的右鍵選單啟用需要的功能。" => {
            "Load the extension, then right-click on an HTTPS site to enable features."
        }
        "欄位填入與儲存提示" => "Inline autofill and save prompts",
        "允許此網站後，點欄位右側的鑰匙或按 Alt + ↓。送出表單後可在桌面確認儲存或更新密碼。" => {
            "Allow the site, then choose a login below the field or press Alt + ↓. Confirm saves and password changes on desktop."
        }
        "選擇「本頁使用 Bloodwarden 通行金鑰」，再點網站的建立或登入按鈕。每次都需要 Windows Hello。" => {
            "Choose “Use Bloodwarden passkey on this page”, then start registration or sign-in. Windows Hello is required each time."
        }
        "在 Chrome 或 Edge 擴充功能頁開啟開發人員模式，載入下方資料夾。只想填入一次時，可直接點工具列的 Bloodwarden。" => {
            "Enable developer mode in Chrome or Edge and load this folder unpacked. Click Bloodwarden in the toolbar for one-time fill."
        }
        "停用瀏覽器連線" => "Disconnect browser",
        "啟用 Chrome 與 Edge 連線" => "Connect Chrome and Edge",
        "已更新瀏覽器設定" => "Browser settings updated",
        "帳戶安全" => "Account security",
        "自動同步已解鎖的線上保險庫（本次執行）" => {
            "Auto-sync unlocked online vaults during this session"
        }
        "每 30 秒檢查一次。編輯期間與鎖定後暫停。" => {
            "Checks every 30 seconds. Pauses while editing or locked."
        }
        "閒置 5 分鐘自動鎖定，或按 Ctrl+L 立即鎖定。" => {
            "Locks after 5 minutes of inactivity. Press Ctrl+L to lock now."
        }
        "這裡還沒有項目" => "No items yet",
        "沒有符合的項目" => "No results",
        "新增項目" => "New item",
        "清除搜尋" => "Clear search",
        "項目" => "Items",
        "保險庫" => "Vault",
        "工具" => "Tools",
        "管理" => "Manage",
        "搜尋  Ctrl+F" => "Search  Ctrl+F",
        "搜尋保險庫" => "Search vault",
        "可使用 has:attachment、has:otp、is:favorite 或 #資料夾" => {
            "Try has:attachment, has:otp, is:favorite or #folder"
        }
        "反轉排序" => "Reverse order",
        "新增項目  Ctrl+N" => "New item  Ctrl+N",
        "符合度" => "Relevance",
        "隱藏機密欄位" => "Hide sensitive fields",
        "顯示機密欄位" => "Show sensitive fields",
        "移除最愛" => "Remove favorite",
        "加入最愛" => "Add favorite",
        "編輯" => "Edit",
        "確認" => "Confirm",
        "確認刪除" => "Confirm deletion",
        "密碼" => "Password",
        "複製密碼" => "Copy password",
        "少於 12 個字元" => "Under 12 characters",
        "複製驗證碼" => "Copy code",
        "無法產生驗證碼，請檢查金鑰格式" => {
            "Could not generate a code. Check the secret format."
        }
        "此金鑰已過期或格式不支援" => "Expired or unsupported passkey",
        "移除通行金鑰" => "Remove passkey",
        "移除後可能無法登入。請先確認網站有其他登入方式。此操作不會撤銷網站上的登記。" => {
            "You may lose access. Check for another sign-in method first. This does not revoke the website registration."
        }
        "確認移除金鑰" => "Confirm removal",
        "筆記" => "Notes",
        "密碼歷程" => "Password history",
        "尚無筆記內容" => "No notes yet",
        "此項目僅供檢視" => "This item is read-only",
        "儲存" => "Save",
        "項目類型" => "Item type",
        "名稱" => "Name",
        "項目名稱" => "Item name",
        "產生新密碼" => "Generate password",
        "無資料夾" => "No folder",
        "資料夾" => "Folder",
        "加入我的最愛" => "Favorite",
        "欄位名稱" => "Field name",
        "內容" => "Value",
        "隱藏" => "Hidden",
        "移除新欄位" => "Remove field",
        "新增自訂欄位" => "Add custom field",
        "自訂欄位" => "Custom fields",
        "欄位操作" => "Field actions",
        "欄位類型" => "Field type",
        "移除欄位" => "Remove field",
        "文字" => "Text",
        "布林值" => "Boolean",
        "請先清空內容，再改用布林值" => "Clear the value before switching to Boolean",
        "連結欄位（唯讀）" => "Linked field (read-only)",
        "上移" => "Move up",
        "下移" => "Move down",
        "新增網站" => "Add website",
        "網站操作" => "Website actions",
        "移除網站" => "Remove website",
        "匹配規則" => "Match detection",
        "預設（同源）" => "Default (origin)",
        "基礎網域" => "Base domain",
        "主機" => "Host",
        "開頭符合" => "Starts with",
        "完全符合" => "Exact",
        "正規表示式" => "Regular expression",
        "永不符合" => "Never",
        "欄位名稱重複或無效" => "Duplicate or reserved field name",
        "正規表示式無效或過於複雜" => "Invalid or overly complex regular expression",
        "不支援的匹配規則" => "Unsupported match rule",
        "正規表示式會比對完整網址，請限制允許的主機。" => {
            "Patterns match the full URL. Restrict the allowed hosts."
        }
        "請至少選擇一種字元" => "Select at least one character type",
        "重新產生" => "Regenerate",
        "小寫字母  a–z" => "Lowercase  a–z",
        "大寫字母  A–Z" => "Uppercase  A–Z",
        "數字  2–9" => "Digits  2–9",
        "特殊符號  !@#$" => "Symbols  !@#$",
        "略過容易混淆的字元，例如大寫 I、小寫 l 和數字 1。" => {
            "Excludes ambiguous characters such as I, l and 1."
        }
        "KeePass 操作" => "KeePass action",
        "開啟現有檔案" => "Open existing file",
        "建立 KDBX 4.1" => "Create KDBX 4.1",
        "選擇儲存位置" => "Choose save location",
        "選擇 KDBX 檔案" => "Choose KDBX file",
        "金鑰檔（選填）" => "Key file (optional)",
        "移除金鑰檔" => "Remove key file",
        "更新已儲存的密碼？" => "Update saved password?",
        "儲存新的登入資料？" => "Save this login?",
        "帳號" => "Account",
        "請先確認網站已接受新密碼，再選擇要更新的項目。" => {
            "Check that the site accepted your new password, then choose an item."
        }
        "請先確認網站已接受這組登入資料。" => {
            "Check that the website accepted this login."
        }
        "更新密碼" => "Update password",
        "儲存登入資料" => "Save login",
        "這次不要" => "Not now",
        "確認填入登入資料" => "Confirm autofill",
        "請確認網址。選取帳號後，網站就能讀取登入資料。" => {
            "Check the URL. Selecting an account gives this page access to its login."
        }
        "填入" => "Fill",
        "找不到符合此 HTTPS 網址的登入資料。" => "No logins match this HTTPS origin.",
        "新增附件" => "Add file",
        "替換附件" => "Replace file",
        "附件操作" => "File actions",
        "復原附件變更" => "Undo attachment changes",
        "儲存時移除" => "Remove on save",
        "儲存時替換" => "Replace on save",
        "拖放檔案至此" => "Drop files here",
        "儲存時套用變更 · 每次最多 64 MiB" => "Applied on save · 64 MiB total per save",
        "附件名稱無效" => "Invalid file name",
        "已有同名附件" => "Choose a different attachment name",
        "附件總大小超過 64 MiB" => "Selected files exceed 64 MiB",
        "附件已變更，請重新選取" => "File changed. Select it again.",
        "無法選取此檔案" => "Cannot attach this file",
        "項目已儲存，附件未全部確認。請重新同步並檢查附件。" => {
            "Item saved. Some attachment changes could not be confirmed. Sync and check attachments."
        }
        "連線後可下載附件。" => "Connect to download files.",
        "匯出時會建立未加密的檔案。" => "Export creates an unencrypted file.",
        "顯示加密後大小。匯出檔案不含加密保護。" => {
            "Encrypted size shown. Exported files are unencrypted."
        }
        "匯出附件" => "Export attachment",
        "重新命名附件" => "Rename attachment",
        "移除附件" => "Remove attachment",
        "確認移除" => "Remove",
        "附件名稱" => "File name",
        "重新命名" => "Rename",
        "建立通行金鑰" => "Create passkey",
        "使用通行金鑰登入" => "Sign in with passkey",
        "請開啟可編輯的保險庫" => "Open a writable vault",
        "保險庫已有符合的通行金鑰" => "This passkey already exists in your vault",
        "以 Windows Hello 確認並新增登入項目" => "Confirm with Windows Hello and save",
        "Windows Hello 登入" => "Use Windows Hello",
        "目前保險庫沒有符合網站要求的通行金鑰" => {
            "No eligible passkeys in this vault"
        }
        "登入資料" => "Logins",
        "安全筆記" => "Secure notes",
        "付款卡" => "Cards",
        "身分資料" => "Identities",
        "SSH 金鑰" => "SSH keys",
        "銀行帳戶" => "Bank accounts",
        "駕照" => "Driver licenses",
        "護照" => "Passports",
        "其他" => "Other",
        "使用者名稱" => "Username",
        "網站" => "Website",
        "一次性密碼金鑰" => "TOTP secret",
        "持卡人" => "Cardholder",
        "品牌" => "Brand",
        "卡號" => "Card number",
        "到期月份" => "Expiration month",
        "到期年份" => "Expiration year",
        "安全碼" => "Security code",
        "稱謂" => "Title",
        "名字" => "First name",
        "中間名" => "Middle name",
        "姓氏" => "Last name",
        "電話" => "Phone",
        "公司" => "Company",
        "地址" => "Address",
        "地址 2" => "Address 2",
        "地址 3" => "Address 3",
        "城市" => "City",
        "州／省" => "State / province",
        "郵遞區號" => "Postal code",
        "國家" => "Country",
        "身分證號" => "ID number",
        "護照號碼" => "Passport number",
        "駕照號碼" => "License number",
        "私密金鑰" => "Private key",
        "公開金鑰" => "Public key",
        "指紋" => "Fingerprint",
        "銀行名稱" => "Bank name",
        "戶名" => "Account holder",
        "帳戶類型" => "Account type",
        "銀行代碼" => "Routing number",
        "分行代碼" => "Branch number",
        "銀行電話" => "Bank phone",
        "出生日期" => "Date of birth",
        "核發國家" => "Issuing country",
        "核發地區" => "Issuing state",
        "發照日期" => "Issue date",
        "發照單位" => "Issuing office",
        "有效期限" => "Expires",
        "駕照類別" => "License class",
        "性別" => "Sex",
        "出生地" => "Place of birth",
        "國籍" => "Nationality",
        "護照類型" => "Passport type",
        "核發單位" => "Issuing authority",
        "核發日期" => "Issued on",
        "格式錯誤" => "Invalid format",
        "缺少金鑰" => "Missing key",
        "缺少識別碼" => "Missing ID",
        "需額外驗證" => "Verification required",
        "缺少類型" => "Missing type",
        "缺少項目金鑰" => "Missing item key",
        "不支援此項目的內容格式" => "Unsupported item format",
        "欄位格式不支援" => "Unsupported field format",
        "其他網站" => "Other websites",
        "請輸入名稱，或確認此項目是否能編輯" => {
            "Enter a name and check editing permissions"
        }
        "項目已變更，請重新同步" => "Item changed. Sync and try again.",
        "請填寫自訂欄位名稱" => "Enter a custom field name",
        "網站資料格式錯誤" => "Invalid website data",
        "同步時帳戶金鑰驗證失敗" => "Account key verification failed during sync",
        "保險庫與登入帳號不符" => "Vault account mismatch",
        "缺少保險庫項目" => "Missing vault items",
        "請先連線登入" => "Sign in online first",
        "移至垃圾桶" => "Move to trash",
        "還原" => "Restore",
        "取消封存" => "Unarchive",
        "請輸入完整的伺服器網址" => "Enter the full server URL",
        "伺服器網址格式不正確" => "Invalid server URL",
        "遠端伺服器必須使用 HTTPS" => "Remote servers require HTTPS",
        "伺服器的金鑰參數超出支援範圍" => "Server key parameters out of bounds",
        "不支援這個金鑰衍生方式" => "Unsupported key derivation method",
        "連線失敗，請檢查伺服器網址、憑證與網路" => {
            "Check your URL, certificate and network connection."
        }
        "登入已過期，請鎖定後重新登入" => "Session expired. Lock and sign in again.",
        "沒有執行這項操作的權限" => "Permission denied",
        "項目已在其他裝置變更，請重新同步" => {
            "Item changed on another device. Sync again."
        }
        "請求過於頻繁，請稍後再試" => "Too many requests. Try again later.",
        "伺服器沒有傳回有效的資料" => "Invalid server response",
        "請輸入電子郵件和主密碼" => "Enter email and master password",
        "找不到離線副本位置" => "Offline copy path unavailable",
        "無法衍生金鑰" => "Key derivation failed",
        "需要兩步驟驗證，請輸入驗證器的動態碼" => {
            "Enter a code from your authenticator."
        }
        "請選擇新裝置驗證並輸入郵件中的驗證碼" => {
            "Choose device email and enter the verification code."
        }
        "伺服器要求其他兩步驗證方式，請使用網頁版登入" => {
            "This account requires another two-step method. Use the web vault."
        }
        "伺服器要求 CAPTCHA，請透過網頁版完成驗證" => {
            "The server requires CAPTCHA. Complete verification in the web vault."
        }
        "伺服器拒絕此用戶端版本，請檢查伺服器的版本要求" => {
            "The server rejected this client version. Check its version requirements."
        }
        "伺服器未接受登入資料，請核對伺服器、電子郵件及主密碼" => {
            "The server rejected the credentials. Check the server, email and master password."
        }
        "伺服器未接受驗證碼，請確認驗證方式並使用新碼" => {
            "Code rejected. Check the verification method and enter a fresh code."
        }
        "伺服器拒絕登入（HTTP 400），請查看伺服器的登入紀錄" => {
            "Sign-in rejected (HTTP 400). Check the server's sign-in logs."
        }
        "登入端點未傳回 JSON（HTTP 400），請檢查伺服器網址及反向代理" => {
            "Unexpected sign-in response (HTTP 400). Check the server URL and reverse proxy."
        }
        "伺服器未傳回加密金鑰" => "Missing encrypted key",
        "無法解鎖保險庫" => "Could not unlock vault",
        "登入時帳戶金鑰驗證失敗" => "Account key verification failed",
        "缺少登入權杖" => "Missing login token",
        "離線副本僅供查閱" => "Offline copies are read-only",
        "離線模式" => "Offline mode",
        "請輸入資料夾名稱" => "Enter a folder name",
        "保留草稿僅支援 KeePass" => "Keep draft is only available with KeePass",
        "找不到項目" => "Item not found",
        "已送出變更，但同步失敗，請先重新同步確認結果" => {
            "Changes submitted, but sync failed. Sync again to verify."
        }
        "已複製，30 秒後清除" => "Copied. Clears in 30 seconds.",
        "無法使用剪貼簿，請再試一次" => "Clipboard unavailable. Try again.",
        "KeePass · 本機 KDBX" => "KeePass · Local KDBX",
        "V2 · 帳戶證明已驗證" => "V2 · Account proof verified",
        "V1 · 傳統欄位加密" => "V1 · Legacy encryption",
        "這個保險庫已開啟" => "This vault is already open",
        "兩次主密碼不一致" => "Master passwords do not match",
        "這個帳號已開啟" => "Account already open",
        "已匯出未加密的附件" => "Unencrypted file exported",
        "已更新附件" => "Attachments updated",
        "已載入其他變更並保留草稿" => "Changes loaded and draft preserved",
        "已載入外部變更" => "External changes loaded",
        "已儲存 · 備份已建立" => "Saved · Backup created",
        "Windows Hello 已啟用" => "Windows Hello enabled",
        "Windows Hello 未完成" => "Windows Hello did not complete",
        "作業中斷，請重新同步" => "Operation interrupted. Sync again.",
        "驗證未完成" => "Verification incomplete",
        "已回覆通行金鑰請求" => "Passkey response sent",
        "請回到網站重試" => "Please retry on the website",
        "已重新讀取 KeePass 檔案" => "KeePass file reloaded",
        "已與伺服器同步" => "Synced with server",
        "顯示 Bloodwarden" => "Show Bloodwarden",
        "命令面板" => "Command palette",
        "鎖定全部" => "Lock all",
        "鎖定所有保險庫" => "Lock all vaults",
        "隱藏到系統匣" => "Hide to tray",
        "結束 Bloodwarden" => "Quit Bloodwarden",
        "同步" => "Sync",
        "新增保險庫" => "Open another vault",
        "搜尋項目或輸入 > 查找命令" => "Search items or type > for commands",
        "搜尋項目、#資料夾、@帳戶、type: 或 > 命令" => {
            "Search items, #folder, @account, type: or > commands"
        }
        "↑↓ 選擇     Enter 執行     Esc 關閉" => "↑↓ Select     Enter Run     Esc Close",
        "設定" => "Settings",
        "命令面板  Ctrl+K" => "Command palette  Ctrl+K",
        "隱藏到系統匣  Ctrl+H" => "Hide to tray  Ctrl+H",
        "視窗與語言" => "Window and language",
        "關閉視窗時隱藏到系統匣" => "Hide to tray on close",
        "語言" => "Language",
        "隱藏視窗時仍會自動鎖定。可從系統匣選單結束程式。" => {
            "Auto-lock remains active when hidden. Quit from the tray menu."
        }
        "無法啟動系統匣" => "System tray unavailable",
        "先儲存或取消目前操作。" => "Finish or cancel the current task first.",
        "全域快捷鍵" => "Global shortcuts",
        "修飾鍵" => "Modifiers",
        "按鍵" => "Key",
        "還原預設" => "Reset to defaults",
        "快捷鍵已被占用，請選擇其他組合。" => {
            "Shortcut unavailable. Choose another combination."
        }
        "無法儲存快捷鍵設定。" => "Could not save shortcuts.",
        "快捷鍵尚未啟用" => "Shortcut inactive.",
        "目前使用" => "Active shortcut",
        "停用" => "Off",
        "套用" => "Apply",
        "在任何應用程式中使用。選好組合後按該列的「套用」。" => {
            "Available in any app. Choose a combination, then click Apply on that row."
        }
        "繼續編輯" => "Resume editing",
        "返回命令面板" => "Back to commands",
        "複製新密碼" => "Copy a new password",
        "密碼片語" => "Passphrase",
        "隨機單字" => "Random word",
        "分隔符號" => "Separator",
        "電子郵件或網域" => "Email or domain",
        "首字母大寫" => "Capitalize",
        "加入數字" => "Include a number",
        "最近複製 · 鎖定時清除" => "Recently copied · cleared on lock",
        "清除歷程" => "Clear history",
        "載入" => "Load",
        "複製" => "Copy",
        "請輸入電子郵件或網域" => "Enter an email or domain",
        "此項目包含未加密的 HTTP 網址。請核對網站是否支援 HTTPS。" => {
            "This item includes an HTTP address. Check whether the site supports HTTPS."
        }
        "解鎖保險庫" => "Unlock vault",
        "匯入保險庫" => "Import vault",
        "匯出保險庫" => "Export vault",
        "已儲存明文 CSV" => "Plaintext CSV saved",
        "已儲存加密 JSON" => "Encrypted JSON saved",
        "儲存明文 CSV" => "Save plaintext CSV",
        "我了解 CSV 含明文密碼及驗證碼金鑰" => {
            "I understand CSV includes plaintext passwords and TOTP secrets"
        }
        "匯出 CSV" => "Export CSV",
        "分享檔案" => "Send file",
        "邀請成員" => "Invite member",
        "確認傳送邀請" => "Send invitation",
        "檢查邀請" => "Review invitation",
        "更多解鎖選項" => "More unlock options",
        "按 Enter 解鎖" => "Press Enter to unlock",
        "成員" => "Members",
        "近七日活動" => "Last 7 days",
        "離開組織…" => "Leave organization…",
        "確認離開" => "Confirm departure",
        "匯入 Bitwarden JSON" => "Import Bitwarden JSON",
        "匯出 Bitwarden JSON" => "Export Bitwarden JSON",
        "分享連結" => "Send links",
        "建立分享連結" => "Create Send",
        "組織與集合" => "Organizations and collections",
        "管理共享集合" => "Manage collections",
        "移至組織…" => "Move to organization…",
        "確認變更" => "Confirm changes",
        "套用集合" => "Apply collections",
        "沒有可用的組織" => "No organizations available",
        "複製連結" => "Copy link",
        "確認撤銷" => "Confirm revocation",
        "撤銷" => "Revoke",
        "已更新 Bitwarden" => "Bitwarden updated",
        "確認匯入" => "Confirm import",
        "預覽匯入" => "Preview import",
        "檔案密碼" => "File password",
        "確認密碼" => "Confirm password",
        "選擇檔案" => "Select file",
        "儲存加密檔案" => "Save encrypted file",
        "連結密碼（選填）" => "Link password (optional)",
        "有效小時" => "Hours",
        "讀取上限" => "Access limit",
        "新增帳號…" => "Add account…",
        "立即同步" => "Sync now",
        "開啟 KeePass…" => "Open KeePass…",
        "匯出加密副本…" => "Export encrypted copy…",
        "帳號設定…" => "Settings…",
        "登出…" => "Log out…",
        "登出" => "Log out",
        "複製名稱" => "Copy name",
        "複製筆記" => "Copy notes",
        "複製網站" => "Copy website",
        "開啟網站" => "Open website",
        "建立副本" => "Duplicate",
        "複製帳號" => "Copy username",
        "Enter 開啟" => "Enter to open",
        "無法產生驗證碼" => "Could not generate a code",
        "閒置鎖定" => "Auto-lock",
        "清除剪貼簿" => "Clear clipboard",
        "電腦進入睡眠時鎖定所有保險庫" => "Lock all vaults on sleep",
        "自動填入" => "Autofill",
        "依視窗標題推薦帳號（不含瀏覽器）" => {
            "Suggest logins by window title (except browsers)"
        }
        "搜尋登入帳號" => "Search logins",
        "填入中止，請回到原欄位再試一次。" => {
            "Fill stopped. Return to the original field and try again."
        }
        "已逾時，請回到登入欄位再按快捷鍵。" => {
            "Expired. Return to the login field and use the shortcut again."
        }
        "請先解鎖保險庫" => "Unlock the vault first",
        "請先點選登入欄位，瀏覽器需啟用網站填入。" => {
            "Select a login field first. In browsers, enable fill for this site."
        }
        "Enter 填入密碼" => "Enter to fill password",
        "Enter 填入" => "Enter to fill",
        "只填帳號" => "Username only",
        "只填密碼" => "Password only",
        "Esc 關閉" => "Esc to close",
        "合併欄位" => "Merge fields",
        "使用來源的機密值" => "Replace with source secret",
        "附加筆記" => "Append notes",
        "新增欄位，同名時自動編號" => "Add field, numbering conflicts",
        "儲存合併" => "Save merge",
        "引導更換密碼" => "Change password",
        "先在網站更換密碼，成功後再更新這筆登入。" => {
            "Change the password on the site before updating this login."
        }
        "開啟更改頁" => "Open change page",
        "若網站未提供此頁面，請從網站的帳戶設定更改。" => {
            "If unavailable, use the site’s account settings."
        }
        "複製目前密碼" => "Copy current password",
        "已在網站成功設定這組新密碼" => "I set this new password on the site",
        "更新保險庫" => "Update vault",
        "已洩漏的密碼" => "Exposed passwords",
        "兩步驟驗證提醒" => "Two-step login available",
        "檢查密碼洩漏" => "Check for breaches",
        "開始檢查" => "Start check",
        "本次比對未找到洩漏紀錄" => "No matches in the last check",
        "沒有可檢查的密碼" => "No passwords to check",
        "次數" => "Count",
        "未檢查" => "Unchecked",
        "停止" => "Stop",
        "正在比對密碼…" => "Checking passwords…",
        "請先執行密碼洩漏檢查" => "Run a password check first",
        "本次查詢失敗，結果未更新。" => "Check failed. Results unchanged.",
        "只傳送密碼 SHA-1 雜湊的前五碼，不會傳送完整雜湊、密碼、帳號或網站。服務會看到你的 IP 位址。" => {
            "Only the first five characters of each SHA-1 hash are sent. Passwords, full hashes, usernames and sites stay here. The service sees your IP address."
        }
        "查詢結果只保留在本次解鎖期間。查無紀錄不代表密碼安全。" => {
            "Results are cleared on lock. A missing match does not guarantee a safe password."
        }
        "保留此筆並清理副本" => "Keep this login and review copies",
        "清理重複登入項目" => "Review duplicate logins",
        "只將勾選的副本移至垃圾桶，可從垃圾桶還原。附件、驗證碼和其他資料不會合併。" => {
            "Only checked copies move to Trash. You can restore them later. Attachments, codes and other data will not be merged."
        }
        "保留" => "Keep",
        "密碼不同" => "Different password",
        "筆記不同" => "Different notes",
        "其他欄位" => "Additional fields",
        "密碼相同" => "Same password",
        "確認移至垃圾桶" => "Move selected to Trash",
        "已將選取的副本移至垃圾桶" => "Selected copies moved to Trash",
        "清理中斷，部分項目可能已移至垃圾桶。請立即重新同步。" => {
            "Cleanup interrupted. Some items may have moved to Trash. Sync before retrying."
        }
        "項目已變更，請重新同步後再檢查。" => {
            "Items changed. Sync and review again."
        }
        "設定指南" => "Setup guide",
        "無法開啟設定指南" => "Could not open guide",
        "網站支援兩步驟驗證。此筆未存驗證碼或通行金鑰。" => {
            "Two-step login available. No code or passkey saved here."
        }
        "已洩漏" => "Exposed",
        "過短" => "Short",
        "重用" => "Reused",
        "副本" => "Copy",
        "到期" => "Expiry",
        "舊密碼" => "Old",
        "全部健檢結果" => "All findings",
        "過短的密碼" => "Short passwords",
        "重複使用的密碼" => "Reused passwords",
        "HTTP 網站" => "HTTP websites",
        "重複登入項目" => "Duplicate logins",
        "超過三年的密碼" => "Passwords over 3 years old",
        "已到期或即將到期的卡片" => "Expired or expiring cards",
        "相同網站與帳號" => "Same site and username",
        "使用相同密碼的項目" => "Same password",
        "健檢篩選" => "Filter findings",
        "顯示全部結果" => "Show all",
        "查看重複項目" => "View duplicates",
        "查看重用項目" => "View reuse",
        "這個分類沒有健檢結果" => "No findings in this category",
        "最近修改" => "Modified",
        "日期" => "Date",
        "分組" => "Grouped",
        "全部" => "All",
        "篩選驗證碼" => "Filter codes",
        "所有驗證碼" => "All codes",
        "尚無最近使用的驗證碼" => "No recently used codes",
        "還沒有動態驗證碼" => "No verification codes",
        "點擊任一張驗證碼卡片複製後，會顯示在這裡。" => {
            "Copy a code to see it here."
        }
        "在登入項目中加入一次性密碼金鑰後，驗證碼會顯示在這裡。" => {
            "Add a code secret to a login to see it here."
        }
        "倒數結束時會更新所有相同週期的驗證碼" => {
            "Every code with this period renews when the ring runs out."
        }
        "開啟項目" => "Open item",
        "再次檢查密碼洩漏" => "Check again",
        "僅傳送密碼 SHA-1 雜湊的前 5 碼至 Have I Been Pwned，密碼絕不離開此裝置。" => {
            "Sends only the first 5 characters of each password's SHA-1 hash to Have I Been Pwned. Passwords never leave this device."
        }
        "狀態良好" => "Looking good",
        "沒有發現過短、重複使用或未加密的密碼。可執行密碼洩漏檢查進一步確認。" => {
            "No weak, reused or unsecured passwords. Check for breaches to be sure."
        }
        "沒有發現需要注意的密碼風險。" => "No issues found.",
        "新增驗證碼" => "Add code",
        "更新卡片" => "Update card",
        "這些密碼曾出現在已知外洩紀錄中，請儘速至各網站更換。" => {
            "These passwords appear in known breaches. Change them on each site."
        }
        "只要其中一個網站外洩，所有共用相同密碼的帳號都會暴露。請為每個網站設定獨立密碼。" => {
            "One leak exposes every site that shares a password. Give each its own."
        }
        "過短或過於簡單的密碼容易被猜測，建議更換為更長的隨機密碼。" => {
            "Short or simple passwords are easy to guess. Generate a longer one."
        }
        "這些網站使用未加密的 http:// 連線，密碼可能以明文傳輸。" => {
            "These sites are saved with http://, so the password travels unencrypted."
        }
        "這些網站支援兩步驟驗證，建議開啟後將驗證碼金鑰存到這裡。" => {
            "These sites offer one-time codes. Turn two-step login on there, then save the code here."
        }
        "已到期或將在 60 天內到期，收到新卡後請更新到期日。" => {
            "Expired, or expiring in the next two months. Put the new card's dates in once it arrives."
        }
        "相同網站與帳號被重複儲存了多筆，建議保留正確的一筆並合併或清理副本。" => {
            "The same username for the same site, saved more than once. Keep the one that's right and clean up the rest."
        }
        "已超過三年未更換。若為重要帳號，建議更新為新的獨立密碼。" => {
            "Unchanged for three years or more. Worth updating for an account that matters."
        }
        "通知" => "Notifications",
        "清除" => "Clear",
        "沒有待處理的通知" => "Nothing waiting.",
        "關閉通知" => "Dismiss",
        "已略過部分項目" => "Some items skipped",
        "離線副本錯誤" => "Offline copy error",
        "強度良好 · 獨立密碼" => "Strong · unique",
        "密碼過短" => "Weak password",
        "未加密網站（HTTP）" => "Sent unencrypted (http://)",
        "超過三年未更換" => "Unchanged for over 3 years",
        "可開啟兩步驟驗證" => "Two-step login available",
        "類型" => "Type",
        "卡片" => "Card",
        _ => value,
    }
}
macro_rules! localized {
    ($zh:literal,$en:literal $(,$arg:expr)* $(,)?) => {
        if crate::lang::english(){format!($en $(,$arg)*)}else{format!($zh $(,$arg)*)}
    }
}
pub(crate) use localized;
