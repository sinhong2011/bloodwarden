# Move personal items between vaults
Use Bitwarden JSON to transfer personal items between online Bitwarden or Vaultwarden accounts.

## Export from the source account

1. [Switch to the source vault](accounts.md). Open the account menu at the bottom left and choose **Export vault**.
2. Choose **Bitwarden JSON**. Enter and confirm a separate file password of at least 12 characters. Keep it for the import.
3. Choose **Select file**, pick a new filename and click **Save encrypted file**. Wait for **Encrypted JSON saved**.

The export includes readable personal items. It excludes attachments, trash, organization items and Sends.

## Preview before importing

1. Switch to the destination account. Choose **Import vault** from the account menu and select **Bitwarden JSON**.
2. Select the file, enter its password and choose **Preview import**. A file can contain up to 10,000 items and be at most 32 MiB.
3. Review the new and skipped counts. Choose **Confirm import**, then check several items in the destination.

Existing IDs are skipped. Items with new IDs can create duplicates. If sync fails, check the destination before retrying.

## When you need CSV

Choose **Bitwarden CSV** on both screens. CSV covers only logins and secure notes. It omits attachments, passkeys, password history, custom field types and website matching rules.

> ! CSV contains plaintext passwords and verification code keys. Check the destination folder before saving.
