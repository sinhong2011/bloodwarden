# Use cw from PowerShell
Check the desktop app’s status, open the command palette and request a single field from an unlocked vault.

## Set up the command

Keep `cw.exe` beside `Bloodwarden.exe` in a dedicated folder. Open PowerShell there and run `.\cw.exe install` to add the folder to your user PATH. Open a new terminal and run `cw version`. To remove the PATH entry later, run `cw uninstall`.

## Connect to the desktop

Start Bloodwarden. In **Settings → Developer**, enable **Allow cw desktop commands**. Run `cw status` to see how many tabs are unlocked. Use `cw palette` to open the [command palette](palette.md).

## Request a username

Enable **Allow cw list, get and code** only when you need reads. Unlock the vault and substitute an item name for `Example`.

```powershell
cw list Example
cw get "Example" --field username
```

Check the calling program and request before approving each read with Windows Hello. Press **Esc** to decline. If several items match, use the item ID from the list.

> ! Without `--field`, `cw get` prints the password. Output is plaintext and can remain in terminal logs. Keep secrets out of command arguments.
