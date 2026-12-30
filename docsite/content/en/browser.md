# Fill logins in Chrome and Edge
Try a single fill from the toolbar before granting a site ongoing access.

## Connect a browser profile

1. In Bloodwarden, open **Settings → Browser** and select **Connect Chrome and Edge**. Repeat this step if you move the desktop app.
2. Visit `chrome://extensions` or `edge://extensions`. Enable **Developer mode**, choose **Load unpacked** and select the `extension` folder supplied with your desktop build.
3. [Unlock the right vault](accounts.md). On an HTTPS sign-in page, click the Bloodwarden toolbar icon. Check the address and choose a login. Submit the form yourself.

## Fill from a field

In the extension options, enter one trusted host per line, such as `login.example.com`, and choose **Allow sites**. Permission applies to that host in this browser profile.

Click a login field or press **Alt+Down**. Use the arrow keys to choose an account, then press **Enter** to fill or **Esc** to dismiss.

> ! The page can read filled values. Before accepting a save or update prompt, check that the site accepted your password and that Bloodwarden shows the intended vault and account.

## Use a passkey once

Right-click the HTTPS page and select **Use a Bloodwarden passkey on this page**. Start registration or sign-in within 60 seconds. Verify the site and account in Bloodwarden before approving with Windows Hello.
