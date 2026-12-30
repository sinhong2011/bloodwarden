# Open a KeePass file
Use a local `.kdbx` vault without a server or an internet connection.

## Check an existing vault

1. Choose **KeePass** and **Open existing file**. Select **Choose KDBX file** and open a copy of your vault.
2. Enter the master password. If the vault requires a key file, select it under **Key file (optional)**. Leave the password blank only for a vault created with a key file alone.
3. Leave editing off and choose **Open KeePass**. Check a few folders and entries before making changes.

To start fresh, choose **Create KDBX 4.1**, select a new location and enter your master password twice. If you add a key file, keep both. You need both to reopen the vault.

## Save a change

KDBX 3 stays read-only. For KDBX 4.0 or 4.1, enable **Allow editing KDBX 4 (experimental)** before opening the file. Edit an entry and press **Ctrl+S**.

> ! Each save leaves a `.bak.kdbx` backup alongside the vault and writes KDBX 4.1. Keep a separate original because some plugin data may be lost.

## Resolve an external change

If another app updates the file while you edit, saving pauses. Choose **Keep draft and sync** if a different entry changed. For a conflict on the same entry, preserve your changes before choosing **Discard draft and reload**.
