# Get started with Bloodwarden
Open your first vault on Windows, find a login and lock your vaults with one shortcut.

![The Bloodwarden vault with categories on the left, items in the middle and the selected login on the right.](../../../docs/screenshots/vault.png)

## Start the desktop app

1. Download the Windows x64 ZIP and `SHA256SUMS.txt` from [Bloodwarden releases](https://github.com/sinhong2011/bloodwarden/releases). Verify the ZIP against the matching checksum and extract the entire archive to a dedicated folder. You can also [build from source](build.md).
2. Launch `Bloodwarden.exe` and keep `cw.exe` beside it. For [browser fill](browser.md), use the `extension` folder from the ZIP or, if you built from source, from the repository root.

> ! This preview is unsigned. Use a test account or a copy of your vault for your first session.

## Open a vault

- **Local file** — Choose KeePass and open a copy of a `.kdbx` file. [Start in read-only mode](keepass.md) to inspect its entries.
- **Cloud account** — Choose the Bitwarden region you registered with or enter your self-hosted server URL. Then [sign in to your account](accounts.md).

## Find a login

Press **Ctrl+F** and type a website name. Select a result and check its website and username in the detail pane. Press **Ctrl+K** to open the [command palette](palette.md) and try `type:login`. Press **Esc** to return to the vault.

## Lock before leaving

Press **Ctrl+L** to lock every vault. Adjust idle locking and clipboard clearing in **Settings → Security**.

> **Upgrading from Cwarden?** Exit the old app first. Bloodwarden keeps your existing settings and data paths. [Reconnect Chrome or Edge](browser.md) if you use the extension.
