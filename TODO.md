# TODO

## Manual test

The user did these tests on 2026-12-01 with a real WhatsApp login.

- [x] Sign in with the QR code. The login survives a restart.
- [x] A real toast appears with the name "WhatsApp" while the window is hidden in the tray.
- [x] A click on the toast shows the window and opens the chat. This covers the `src/notify.js` edit that came after the review.
- [x] The tray menu item "Quit" stops the app.
- [x] The tooltip shows the unread count.
- [x] An external link opens in the default browser.
- [ ] Test the tray left click and the menu item "Show WhatsApp". The user did not report on these.
- [x] Start test of the release executable (2026-12-01): the window title, the WebView2 profile folder, and the registry entry are correct.

## Known limits

The adversarial review found these limits.

- [ ] Runtime errors after startup (toast failure, browser open failure) go only to stderr. A release build does not show stderr. A log file is a possible fix.
- [ ] A click on a toast in the Action Center can do nothing after the toast left the screen. The app has no COM activator. Not tested.
- [ ] `about:blank` and `blob:` new-window requests are denied with no fallback, for example a PDF in a blob tab. Not tested.
- [ ] Low, not proven: a second start with no foreground right (Task Scheduler, a background launcher) shows the first window, but it can stay behind the active app and only flash in the taskbar.
- [ ] Low, not proven: a second start in the few milliseconds after "Quit" can exit with code 0 while the first instance also exits. Then no app runs.
- [ ] Note: an instance of a build older than the single-instance guard has no mutex. A new build next to it is a separate instance until the old process stops. This is a one-time effect.

## Open tests

Toast tag and `close()` (branch `feat/toast-tag`). No run test was possible, because the app of the user was in operation.

- [x] A toast still appears with the name "WhatsApp". The user confirmed this on 2026-12-01 with the release build.
- [x] A click on the toast still shows the window and opens the chat. Confirmed.
- [x] Two messages in one chat give one toast, not two. Confirmed.
- [x] A toast goes away when the chat is read in the app. Confirmed, so WhatsApp Web calls `close()`.
- [x] WhatsApp Web uses one tag for each chat. The one-toast result shows this.
- [x] Windows accepts the 16-character toast key and the group name on the Windows build of the user. The toast result shows this.

- [x] Two-instance run test with the release build (2026-12-01): the second start exited with code 0 in 54 ms. The hidden window of the first instance came to the foreground. One process stayed.

## Deploy and ops

- No SQL, env var, or migration step. Build the new executable and replace the old one. Stop the old process first (see the note above). This is valid for the toast tag change too.

## Not built

These items need a decision by the user.

- [ ] Exe icon resource.
- [ ] Autostart with Windows.
- [ ] Installer.
- [ ] Start minimized to the tray.
- [x] Run `git init` for the folder. The user did this on 2026-12-01. The branch is `main`.
