# WhatsApp Tray

Unofficial Windows tray wrapper for WhatsApp Web. No relation to WhatsApp or Meta.

## Stack

- Rust edition 2024, Windows 11 only. Needs WebView2 Runtime and the Visual Studio C++ build tools.
- Crates: tao, wry, tray-icon, windows, open, serde_json, url, winreg, windows-sys.

## Commands

```powershell
cargo run
cargo build --release
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

The project has no unit tests. Run the two checks before each change is final.

## File map

- `src/main.rs`: window, tray, navigation rules, IPC, toasts, registry.
- `src/toast.rs`: the `Toasts` struct. Shows, replaces, and closes toasts through WinRT.
- `src/download.rs`: download handlers. Tests the source, cleans the file name, shows the `Save As` dialog.
- `src/notify.js`: injected at page start. Replaces `window.Notification`.
- `README.md`: user docs. `TODO.md`: open items.

## Rules

- Target Windows only. Do not add cross-platform code.
- Use no WhatsApp logo or image assets. Generate the tray icon in code.
- Accept IPC only from the origin `https://web.whatsapp.com`.
- JSON-encode each page-controlled string before it goes into evaluated script.
- Pass only `http` and `https` URLs to `open`.
- Keep the WebView2 profile in `%LOCALAPPDATA%\whatsapp-tray\`.
- Keep the app single-instance through the named mutex and event. Do not find the window by its title.
- Never pass a page tag to Windows directly. Use the hashed toast key.
- Build toast XML through the DOM. Do not format page text into XML.
- Permit a download only from a `blob:` URL with the origin `https://web.whatsapp.com`, or from an `https` WhatsApp host.
- Let the user select the download path in the `Save As` dialog. Do not save a download with no dialog.
- Never use a page file name before `safe_file_name` cleans it.
- Replace an existing file only through the overwrite prompt of the dialog.

## Session note: 2026-12-01

- Built the app `whatsapp-tray`: window, tray, toasts through injected script, unread count in the tooltip, navigation rules.
- An adversarial review passed after one fix round. The checks and a 10-second start test pass.
- After the review, one low finding was fixed in `src/notify.js`: a toast click dispatches `click`, then calls `close()`. The refuter did not see this edit.
- The release build passes. The release executable started with the window title "WhatsApp", the WebView2 profile folder, and the registry entry for the toast name.
- The user tested by hand with a real login: QR login, restart, toast, toast click, tooltip count, external link. All passed.
- The user ran `git init`. The user chose `main` for the first commits. There is no `dev` branch.
- Open items and known limits are in `TODO.md`.

## Session note: 2026-12-01 (single instance)

- Built a single-instance guard in `src/main.rs`: the mutex `Local\WhatsAppTray.App.Instance` and the auto-reset event `Local\WhatsAppTray.App.Show`. A second start signals the event and exits with code 0. If the first instance does not answer in about 1 second, a message box shows and the exit code is 1. `Cargo.toml` has more `windows-sys` features and no new crate.
- The review failed the first version on one medium finding: a failure of the best-effort call `AllowSetForegroundWindow` stopped the signal. The builder fixed it and the recheck passed. The checks and `cargo build` pass.
- The two-instance run test passed with the release build: the second start exited with code 0, and the hidden first window came to the foreground.
- Branch: `feat/single-instance`.

## Session note: 2026-12-01 (toast tag)

- Built `src/toast.rs`: toasts honour the notification `tag` and `close()`. A new toast with the same non-empty tag replaces the earlier one. The crate `tauri-winrt-notification` is replaced by `windows` 0.62.2.
- The review failed the first version on one medium finding (`close()` of an older notification removed the newer toast) and 3 low findings. The builder fixed all 4 and the recheck passed. The checks and `cargo build` pass.
- The user tested the release build by hand: toast, toast click, one toast for each chat, and toast removal when the chat is read. All passed.
- WhatsApp Web uses one notification tag for each chat and calls `close()` when the chat is read.
- Branch: `feat/toast-tag`.

## Session note: 2026-12-01 (downloads)

- Built `src/download.rs`: file download support. Before, a click on the download control did nothing, because the navigation rules cancelled the `blob:` URL. Now `open_if_external` permits a `blob:` URL with the origin `https://web.whatsapp.com`, and the webview has a download-started handler and a download-completed handler. `Cargo.toml`: the `windows` crate has more features (`Win32_System_Com`, `Win32_UI_Shell`, `Win32_UI_Shell_Common`, `Win32_Foundation`). No new crate.
- First version: automatic save in the Downloads folder with a ` (1)` suffix. The review failed it on one medium finding (a file name with `:` addressed an alternate data stream of an existing file) and 4 low findings. The builder fixed all 5 and the recheck passed.
- The user tested it with a real login and saw nothing happen. A run with temporary log lines (now removed) showed that the files were in the Downloads folder, but the app gave no sign. The log also showed that WhatsApp Web clicks an anchor with a `blob:` URL, the handler gets that URL, and WebView2 honours the path that the handler sets.
- The user asked for a dialog. Second version: the app shows the `Save As` dialog (`IFileSaveDialog`), owned by the main window, for a permitted download. The dialog has the cleaned name, starts in the Downloads folder, then keeps the last folder. A cancel refuses the download. The app adds no ` (1)` suffix, and the dialog asks before it replaces a file. A dialog error or a failed download writes one line to stderr.
- The review passed with 3 low findings. The orchestrator fixed one after the review: a failure of `SetDefaultFolder` no longer stops the download. The refuter did not see this edit. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo build --release` pass.
- The user has not tested the dialog by hand. The hand test is open in `TODO.md`. Branch: `feat/downloads`.
