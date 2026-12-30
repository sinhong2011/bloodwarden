# Search and the command palette
Use **Ctrl+F** to search the current vault or **Ctrl+K** to search across all unlocked vaults.

![The command palette over the vault, filtering logins in an Engineering folder.](../../../docs/screenshots/overlay.png)

## Combine filters

**Ctrl+F** takes you to **All items**. On the **Verification codes** page it searches codes instead. To stay in a folder, click its search box.

Open **Search filters** beside the search box. Pick **Favorites** or **Has verification code**. Select a filter again to turn it off. **Remove filters** keeps your search terms and folder scope.

- `has:otp` finds items with verification codes.
- `is:favorite has:attachment` finds favorites that also have attachments.
- `has:passkey` finds items with passkeys.
- `is:reused` shows items with reused passwords.

## Search across vaults

Press **Ctrl+K**. Use `@` for an account, `#` for a folder or `type:` for an item type. Press **Tab** to accept a suggestion. For a vault named Work Vault.kdbx, try this example.

```text
@"Work Vault.kdbx" #Engineering type:login git
```

## Act on a result

Move with **↑** and **↓**. Press **Enter** to open the selected item or **Tab** to see its actions. Press **Esc** to return from actions to results. From results, press **Esc** or click outside the panel to close it. The main window keeps its size and position.

From another app, press **Ctrl+Alt+Shift+K** for the detached palette. If it shows **Autofill**, check the destination before pressing **Enter** to fill the selected login. See the [keyboard guide](shortcuts.md) for more actions.
