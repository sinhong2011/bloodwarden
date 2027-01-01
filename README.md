# Bloodwarden for Windows

English · [繁體中文](README.zh-TW.md) · [User guide](https://sinhong2011.github.io/bloodwarden/en/) · [Build for Windows x64](#build-and-test) · [Published releases](https://github.com/sinhong2011/bloodwarden/releases)

Bloodwarden is a native Windows password manager for Bitwarden, Vaultwarden and KeePass. Open a local KDBX file without a server, or sign in to a hosted vault. Search across unlocked accounts, fill logins in Chrome and Edge, and approve developer tools with Windows Hello.

> **Preview software** · The Windows binaries are unsigned and Bloodwarden has not undergone an independent security audit. Start with a test account or a copy of your vault.

![Bloodwarden showing a KeePass vault with a folder sidebar, login list and GitHub account details](docs/screenshots/vault.png)

**[Offline guides](docsite/README.md)** · Open `docsite/en/index.html` in the extracted Windows package. From source, run `node docsite/build.mjs` and open `dist/docsite/en/index.html`.

## Get started

1. Download the Windows x64 ZIP and `SHA256SUMS.txt` from [Bloodwarden releases](https://github.com/sinhong2011/bloodwarden/releases). Run `Get-FileHash .\Bloodwarden-Windows-x64-*.zip -Algorithm SHA256`, compare the result with the matching entry in `SHA256SUMS.txt` and extract the entire ZIP to a dedicated folder. You can also [build from source](#build-and-test).
2. Launch `Bloodwarden.exe`. Choose KeePass, Bitwarden US, Bitwarden EU or a self-hosted server. Use the account menu at the bottom left to add or switch vaults.
3. Open Settings to choose English, Traditional Chinese or Simplified Chinese, set the idle timeout and configure clipboard clearing. Windows Hello quick unlock lasts for the current app session. After a restart, use your master password again.

**Upgrading from Cwarden?** Exit the old app first. Bloodwarden keeps the existing `%LOCALAPPDATA%\Cwarden` files, `HKCU\Software\Cwarden` preferences and KeePass field names. Reconnect Chrome and Edge in Settings to register the renamed executable, then reload the extension in each profile. The extension ID and `com.cwarden.bridge` host ID remain the same. Check `where.exe cw` if you moved the app, and update your SSH agent path to `\\.\pipe\Bloodwarden.SSH`.

Press **Ctrl+K** or click **Find items or run commands** to open the command palette over the vault. The main window keeps its size and position. Press **Esc** or click outside the palette to dismiss it. If Bloodwarden is hidden in the tray, the palette opens on its own and dismissing it leaves the vault hidden.

Open **Search filters** beside the vault search field to combine favorites, verification codes, attachments, passkeys and reused passwords. **Remove filters** keeps your search terms and folder scope.

## Work from the keyboard

| Shortcut | Action |
| --- | --- |
| Ctrl+K | Open the command palette |
| Ctrl+Alt+Shift+K | Open the detached palette from another app |
| Ctrl+Alt+Shift+F | Choose a login for the foreground app |
| Ctrl+F | Search the current vault |
| Ctrl+N / Ctrl+S | Create an item / save an edit |
| Ctrl+R / Ctrl+L | Sync / lock all vaults |
| Ctrl+H | Hide the main window in the system tray |

Global shortcuts are customizable. Type `@` for an account, `#` for a folder or `type:` for an item type. Press Tab to complete a suggestion. For example, `@"Work Vault.kdbx" #Engineering type:login git` searches Engineering and its subfolders. Press Tab on a result to open its actions.

![Command palette filtering logins in the Engineering folder](docs/screenshots/palette.png)

Use `gen 24` for a password or `words 5` for a passphrase. Press Ctrl+R to regenerate, Enter to copy, or Ctrl+Enter to create a login draft in a writable vault without using the clipboard.

## Browser fill and passkeys

1. Enable the Chrome and Edge connection in Bloodwarden Settings. This registers the desktop app as a native messaging host for the current Windows user.
2. In each browser, open `chrome://extensions` or `edge://extensions`, enable developer mode and load the unpacked `extension` folder. Use the toolbar button for one-time access.
3. For inline fill, approve individual HTTPS hosts in extension options. Click a login field or press Alt+Down, then choose an account. Bloodwarden fills the form without submitting it. Review the site, account and destination vault before accepting a save or update prompt. A prompt alone does not confirm the site accepted the password.

Each website on a login has its own matching rule. Default and Host require the same HTTPS host and port. Base domain can include subdomains. Prefix, Exact, Regular expression and Never let you narrow or exclude matches.

For a passkey, open the page context menu and enable Bloodwarden for the next request. Start registration or sign-in within 60 seconds. Verify the origin and account in Bloodwarden, then approve with Windows Hello.

## Vaults and data

- **KeePass** opens existing files read-only by default. KDBX 3 is read-only. Editing KDBX 4.0 and 4.1 is experimental. Saving creates a backup and writes KDBX 4.1. Bloodwarden watches for external changes and pauses writes if it cannot safely reload a file.
- **Bitwarden and Vaultwarden** support existing V1 and V2 account keys, background sync, attachments and optional encrypted offline copies of personal items. Offline copies are read-only. Account key upgrades, SSO and real-time push sync are unavailable.
- **Import and export** personal items with Bitwarden JSON or CSV. Password-protected JSON exports exclude attachments, trash, organization items and Sends. CSV is plaintext, covers logins and secure notes, and loses passkeys, history and URI rules.
- **Sharing** includes text and file Sends, collection management and member invitations subject to server permissions. Review ownership changes and collection access before confirming.
- **Password health** identifies reused passwords, duplicate logins and missing two-step verification. Breach checks are opt-in. Only the first five characters of each password hash are sent to Have I Been Pwned. Review conflicting fields before merging duplicates.

## CLI, Secrets and SSH

Keep `cw.exe` beside `Bloodwarden.exe`. Run `.\cw.exe install` from the extracted folder to add it to your user PATH, then open a new terminal. Run `cw uninstall` to remove the entry.

```powershell
cw status
cw palette
cw list github
cw get "GitHub" --field username
cw code "GitHub"
cw run --profile work
```

Enable only the commands you need under **Settings → Developer**. Each CLI read requires Windows Hello. Output is plaintext and may remain in terminal logs. Use an item ID for ambiguous names.

![Developer settings for CLI access and tool approvals](docs/screenshots/developer.png)

Secrets profiles bind environment variables to fields in unlocked vaults. You can import selected entries from a local `.env` file and detect supported tools. Check the executable, arguments and working directory before approving a launch. Child processes and plugins can read inherited variables.

The SSH agent supports Ed25519 and RSA keys in unencrypted OpenSSH format stored inside the vault. Set `$env:SSH_AUTH_SOCK = '\\.\pipe\Bloodwarden.SSH'` for the current PowerShell session and run `ssh-add -l`. SSH authentication and Git SSH signing require Windows Hello for each signature.

## Build and test

The [Dracula 0.6.0 UI core](docs/DRACULA.md) is included in the repository. No separate Dracula installation is required.

Use Windows x64, PowerShell 7, Visual Studio C++ Build Tools with the Windows SDK, Clang, Git and Rust 1.93.0 (MSVC). Node.js 24 runs the extension tests. If [Blood 0.0.30](https://github.com/anomalyco/blood/releases/tag/v0.0.30) is missing or a different version is on PATH, the build script downloads the official Windows compiler, verifies its SHA-256 checksum and caches it under `target/tools`. Set `$env:BLOOD_EXE` to select an existing 0.0.30 installation.

Run `./scripts/build.ps1` to build `target/release/Bloodwarden.exe` and `target/release/cw.exe`. Cargo builds the Rust vault library and CLI. Blood links the library into the native desktop app. The first build fetches the packages pinned in `desktop/package.lock`.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked -- --test-threads=1
node --test tests/worker.test.cjs
./scripts/build.ps1 -Test
```

`-Test` runs Blood's package checks and native test suite before linking the desktop app. To try the interface with synthetic credentials, build and run a separate test executable. The production build excludes the fixture.

```powershell
./scripts/build.ps1 -UiFixture
$env:BLOODWARDEN_UI_FIXTURE = 'vault'
./target/release/ui-fixture.exe
```

Run `./scripts/build.ps1 -Screens -Test` to exercise the interface offscreen with synthetic data. The same pointer and keyboard sequence runs in light and dark themes at regular and compact widths. A failed interaction reports its step in [the test script](desktop/exercise.blood) and saves a diagnostic image in `.build/ui-tests/`.

To render a documentation image without capturing your desktop, build with `./scripts/build.ps1 -Screens`. Set `$env:BLOODWARDEN_UI_FIXTURE` to `vault`, `palette`, `developer`, `signin`, `edit`, `compact`, `generator`, `codes` or `health`. Prefix a mode with `zh-` for Traditional Chinese or `light-` for the light theme. Run `./target/release/render-fixture.exe | Out-Host` to write `fixture.png` in the current directory. The renderer uses synthetic data.

See the [Traditional Chinese guide](README.zh-TW.md) for Kiri setup, browser tests and detailed limitations, the [feature comparison](docs/PARITY.md) and the [release procedure](docs/RELEASING.md).

## Credits and license

The [Blood desktop UI](desktop/) connects to the [Rust application core](src/lib.rs). [Winc](https://github.com/DEEIX-AI/Winc) informed the UI and fuzzy search, [Triwarden](https://github.com/sinhong2011/triwarden) the Bitwarden workflows, and [Keyguard](https://github.com/AChep/keyguard-app) the KeePass experience.

Licensed under [GPL-3.0-only](LICENSE). See [NOTICE](NOTICE) for third-party credits.
