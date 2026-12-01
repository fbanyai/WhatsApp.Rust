# WhatsApp Tray

Unofficial Windows tray wrapper for WhatsApp Web. No relation to WhatsApp or Meta.

## Stack

- Rust edition 2024, Windows 11 only. Needs WebView2 Runtime and the Visual Studio C++ build tools.
- Crates: tao, wry, tray-icon, tauri-winrt-notification, open, serde_json, url, winreg, windows-sys.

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
