# TODO

## Manual test

These tests need a real WhatsApp login. Nobody has done them yet.

- [ ] Sign in with the QR code. Check that the login survives a restart.
- [ ] Get a real toast. Check that the app name is "WhatsApp". Check that a click shows the window and opens the chat.
- [ ] Test the tray left click and the tray menu.
- [ ] Test close-to-tray and the tooltip unread count.
- [ ] Test that external links open in the default browser.
- [ ] Check in `src/notify.js` that a toast click opens the chat and that the page gets the `close` event. This edit came after the review.
- [x] Start test of the release executable (2026-12-01): the window title, the WebView2 profile folder, and the registry entry are correct.

## Known limits

The adversarial review found these limits.

- [ ] Toast `tag` is sent but not used, and `close()` does not remove a toast. Several messages in one chat give stacked toasts.
- [ ] Runtime errors after startup (toast failure, browser open failure) go only to stderr. A release build does not show stderr. A log file is a possible fix.
- [ ] A click on a toast in the Action Center can do nothing after the toast left the screen. The app has no COM activator. Not tested.
- [ ] `about:blank` and `blob:` new-window requests are denied with no fallback, for example a PDF in a blob tab. Not tested.
- [ ] The app has no single-instance guard. A second launch gives two tray icons and two toasts for each message.
- [ ] WhatsApp Web can use `ServiceWorkerRegistration.showNotification`. The script does not cover that path. Not tested.

## Not built

These items need a decision by the user.

- [ ] Exe icon resource.
- [ ] Autostart with Windows.
- [ ] Installer.
- [ ] Start minimized to the tray.
- [x] Run `git init` for the folder. The user did this on 2026-12-01. The branch is `main`.
