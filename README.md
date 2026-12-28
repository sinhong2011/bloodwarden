# Cwarden for Windows

English · [繁體中文](README.zh-TW.md) · [Download for Windows x64](https://github.com/sinhong2011/cwarden/releases/latest) · [Release notes](docs/releases/0.10.0.md)

Cwarden is a native Windows password manager for Bitwarden, Vaultwarden and KeePass. Open a local KDBX file without a server, or sign in to a hosted vault. Search across unlocked accounts, fill logins in Chrome and Edge, and approve developer tools with Windows Hello.

> **Preview software** · The Windows binaries are unsigned and Cwarden has not undergone an independent security audit. Start with a test account or a copy of your vault.

![Cwarden showing a KeePass vault with a folder sidebar, login list and GitHub account details](docs/screenshots/vault.png)

## Get started

1. Download the Windows x64 ZIP and `SHA256SUMS.txt` from the [latest release](https://github.com/sinhong2011/cwarden/releases/latest). The Windows package includes the browser extension, CLI, licenses and a source archive.
2. Compare the hash with the corresponding line in the checksum file. For version 0.10.0, run `Get-FileHash .\Cwarden-Windows-x64-0.10.0.zip -Algorithm SHA256` in PowerShell.
3. Extract the entire ZIP to a dedicated folder and launch `Cwarden.exe`. Choose KeePass, Bitwarden US, Bitwarden EU or a self-hosted server. Use the account menu at the bottom left to add or switch vaults.
4. Open Settings to choose English or Traditional Chinese, set the idle timeout and configure clipboard clearing. Windows Hello quick unlock lasts for the current app session. After a restart, use your master password again.

**Upgrading?** Exit the old app first. If the executable moved, reconnect your browsers in Settings and check which CLI runs with `where.exe cw`. Reload the extension in each browser profile.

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

1. Enable the Chrome and Edge connection in Cwarden Settings. This registers the desktop app as a native messaging host for the current Windows user.
2. In each browser, open `chrome://extensions` or `edge://extensions`, enable developer mode and load the unpacked `extension` folder. Use the toolbar button for one-time access.
3. For inline fill, approve individual HTTPS hosts in extension options. Click a login field or press Alt+Down, then choose an account. Cwarden fills the form without submitting it. Review the site, account and destination vault before accepting a save or update prompt. A prompt alone does not confirm the site accepted the password.

Each website on a login has its own matching rule. Default and Host require the same HTTPS host and port. Base domain can include subdomains. Prefix, Exact, Regular expression and Never let you narrow or exclude matches.

For a passkey, open the page context menu and enable Cwarden for the next request. Start registration or sign-in within 60 seconds. Verify the origin and account in Cwarden, then approve with Windows Hello.

## Vaults and data

- **KeePass** opens existing files read-only by default. KDBX 3 is read-only. Editing KDBX 4.0 and 4.1 is experimental. Saving creates a backup and writes KDBX 4.1. Cwarden watches for external changes and pauses writes if it cannot safely reload a file.
- **Bitwarden and Vaultwarden** support existing V1 and V2 account keys, background sync, attachments and optional encrypted offline copies of personal items. Offline copies are read-only. Account key upgrades, SSO and real-time push sync are unavailable.
- **Import and export** personal items with Bitwarden JSON or CSV. Password-protected JSON exports exclude attachments, trash, organization items and Sends. CSV is plaintext, covers logins and secure notes, and loses passkeys, history and URI rules.
- **Sharing** includes text and file Sends, collection management and member invitations subject to server permissions. Review ownership changes and collection access before confirming.
- **Password health** identifies reused passwords, duplicate logins and missing two-step verification. Breach checks are opt-in. Only the first five characters of each password hash are sent to Have I Been Pwned. Review conflicting fields before merging duplicates.

## CLI, Secrets and SSH

Keep `cw.exe` beside `Cwarden.exe`. Run `.\cw.exe install` from the extracted folder to add it to your user PATH, then open a new terminal. Run `cw uninstall` to remove the entry.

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

The SSH agent supports Ed25519 and RSA keys in unencrypted OpenSSH format stored inside the vault. Set `$env:SSH_AUTH_SOCK = '\\.\pipe\Cwarden.SSH'` for the current PowerShell session and run `ssh-add -l`. SSH authentication and Git SSH signing require Windows Hello for each signature.

## Build and test

Use Windows x64, the MSVC build tools, Rust 1.93.0 and Node.js 24. The repository pins the Rust toolchain.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked -- --test-threads=1
node --test tests/worker.test.cjs
cargo build --release --locked
```

The screenshots use synthetic data rendered by the app's CPUI test harness. To regenerate them, set `$env:CPUI_UPDATE_SNAPSHOTS=1` and run `cargo test --release --locked readme_screens -- --ignored --test-threads=1`.

See the [Traditional Chinese guide](README.zh-TW.md) for Kiri setup, browser tests and detailed limitations, the [feature comparison](docs/PARITY.md) and the [release procedure](docs/RELEASING.md).

## Credits and license

Built in Rust with CPUI. [Winc](https://github.com/DEEIX-AI/Winc) informed the UI and fuzzy search, [Triwarden](https://github.com/sinhong2011/triwarden) the Bitwarden workflows, and [Keyguard](https://github.com/AChep/keyguard-app) the KeePass experience.

Licensed under [GPL-3.0-only](LICENSE). See [NOTICE](NOTICE) for third-party credits.
