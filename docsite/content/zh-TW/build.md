# 從原始碼建置
在 Windows x64 使用 PowerShell 7 建置 Bloodwarden 桌面程式和命令列工具。

## 準備環境

安裝 Git、Visual Studio C++ Build Tools、Windows SDK、Clang 和 Rust 1.93.0 的 MSVC 工具鏈。擴充套件測試和文件站使用 Node.js 24。

```powershell
git clone https://github.com/sinhong2011/bloodwarden.git
cd bloodwarden
./scripts/build.ps1 -Test
```

建置腳本會在 PATH 中尋找 Blood 0.0.26。若找不到符合版本的編譯器，會改用 `target/tools` 下經過驗證的副本，必要時自動下載。若要指定已安裝的版本，請將 `$env:BLOOD_EXE` 設為該版 `blood.exe` 的完整路徑。

## 啟動程式

建置後，從專案根目錄執行以下命令。

```powershell
./target/release/cw.exe version
./target/release/Bloodwarden.exe
```

## 驗證介面

```powershell
./scripts/build.ps1 -Screens -Test
```

測試使用合成資料，依序檢查深色、淺色與兩種視窗尺寸。若操作未通過，可對照 `desktop/exercise.blood` 的步驟和 `.build/ui-tests/` 內的圖片。

## 建置文件站

```powershell
node docsite/build.mjs
node --test docsite/test.mjs
```

用瀏覽器開啟 `dist/docsite/index.html`。若要移到另一台電腦，請複製整個 `dist/docsite` 資料夾。
