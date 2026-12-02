# WhatsApp Tray

A small Rust app for Windows 11 that shows WhatsApp Web in its own window, hides to the system tray, and shows native toasts for new messages.

This is an unofficial wrapper. It has no relation to WhatsApp or Meta.

## Features

- The close button hides the window to the system tray. The app continues to run and to receive messages.
- Native Windows toasts show new messages. A click on a toast opens the chat.
- A new message in a chat replaces the earlier toast of that chat, when WhatsApp Web gives both the same tag.
- The tray tooltip shows the unread count, for example "WhatsApp - 3 unread".
- The login survives a restart. You scan the QR code only one time.
- Links to other sites open in your default browser.
- A second start shows the window of the app that already runs.
- A download from WhatsApp Web (for example a PDF) shows the Windows "Save As" dialog. The dialog has the file name filled in. You select the folder and the name. If the file exists, the dialog asks before it replaces the file.
- A cancel in the dialog cancels the download. The app refuses a download that does not come from WhatsApp.
- The release executable is one file of about 1.5 MB. It opens no console window.

## Prerequisites

- Windows 11.
- [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Windows 11 includes it.
- [Rust](https://rustup.rs/) 1.85 or later, because the project uses edition 2024. The project was built with Rust 1.100.1.
- The Visual Studio C++ build tools (the "Desktop development with C++" workload).

## Installation

There is no installer. Build the executable from the source.

1. Open a terminal in the project folder.
2. Build the release executable:

   ```powershell
   cargo build --release
   ```

3. Find the executable at `target\release\whatsapp-tray.exe`.
4. Copy the executable to a folder of your choice. It needs no other files.

## Quick start

1. Run `whatsapp-tray.exe`. A window with the title "WhatsApp" shows a QR code.
2. Open WhatsApp on your phone and scan the QR code. Your chats appear.
3. Click the close button. The window goes away and a green icon stays in the system tray.
4. Left-click the tray icon to show the window again.

To run a debug build from the source, use this command:

```powershell
cargo run
```

## Usage

| Action                            | Result                                                  |
| --------------------------------- | ------------------------------------------------------- |
| Click the close button            | The window hides to the tray. The app continues to run. |
| Left-click the tray icon          | The window shows and gets the focus.                    |
| Right-click the tray icon         | The menu opens: "Show WhatsApp" and "Quit".             |
| Select "Quit"                     | The app stops. This is the only way to stop it.         |
| Click a toast                     | The window shows and the chat opens.                    |
| Hold the pointer on the tray icon | The tooltip shows the unread count.                     |
| Click a link to a different site  | The link opens in your default browser.                 |
| Start the app a second time       | The window of the first instance shows.                 |

### Sign out or reset

The app keeps its WebView2 profile (the login, the cache, the cookies) in `%LOCALAPPDATA%\whatsapp-tray\`.

1. Select "Quit" in the tray menu.
2. Delete the folder `%LOCALAPPDATA%\whatsapp-tray\`.
3. Start the app again. It shows a new QR code.

## How it works

```mermaid
graph LR
    A[WhatsApp Web page] -->|new Notification| B[src/notify.js]
    B -->|wry IPC| C[src/main.rs]
    C --> D[Windows toast]
    D -->|click| C
    C -->|show window, call onclick| A
```

- `src/main.rs` creates the window (`tao`), the WebView2 view (`wry`), and the tray icon (`tray-icon`).
- `src/notify.js` runs at page start. It replaces `window.Notification` and sends each notification to Rust over wry IPC.
- Rust accepts IPC only from the origin `https://web.whatsapp.com`.
- `src/toast.rs` shows the toast through direct WinRT calls with the `windows` crate. A click on the toast calls the `onclick` of the page notification.
- The toast key is 16 hex characters from a hash of the page tag. If the tag is empty, the key comes from the nonce and the id. Windows limits the tag length, so the page tag never goes to Windows directly.
- A new notification with the same non-empty tag replaces the earlier toast, on the screen and in the Action Center. Notifications with no tag stack.
- `notification.close()` removes the toast. A close from a notification that does not own the toast does nothing.
- The title is cut at 200 characters and the body at 1000 characters. Rust builds the toast XML through the DOM, so the page cannot add markup.
- Each page load has a nonce, so an old toast cannot click a new notification.
- At start, the app registers the AppUserModelID `WhatsAppTray.App` under `HKCU\Software\Classes\AppUserModelId\`. This gives the toast the name "WhatsApp".
- The app reads the unread count from the page title, for example `(3) WhatsApp`.
- At start, the app creates the named mutex `Local\WhatsAppTray.App.Instance`. If the mutex exists, the app is a second instance.
- The first instance creates the named event `Local\WhatsAppTray.App.Show`. A second start signals this event and exits. The first instance then shows its window.
- The tray icon is generated in code. The project has no image files.

### Navigation rules

| Request                                                              | Result                        |
| -------------------------------------------------------------------- | ----------------------------- |
| Navigation to `web.whatsapp.com`, `*.whatsapp.com`, `*.whatsapp.net` | Stays in the window.          |
| Navigation to a different `http` or `https` host                     | Opens in the default browser. |
| A link that asks for a new window (`http` or `https`, each host)     | Opens in the default browser. |
| A `blob:` URL with the origin `https://web.whatsapp.com`             | Permitted, for downloads.     |
| Other schemes (`file:`, `javascript:`, `blob:` in a new window)      | Blocked.                      |

## Development

Run these checks before a change is final:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

The project has no unit tests. It targets Windows only.

## Troubleshooting

| Problem                                                   | Cause and solution                                                                                                               |
| --------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `cargo` is not found                                      | The terminal is older than the Rust installation. Open a new terminal.                                                           |
| A message box shows an error at start, then the app exits | `LOCALAPPDATA` is not set, the registry write failed, or WebView2 Runtime is not installed. Read the text in the message box.    |
| No toast appears                                          | Check that Windows notifications are on for "WhatsApp" in Settings > System > Notifications. Check that "Do not disturb" is off. |
| "WhatsApp is already running but does not respond"        | The first instance hangs or is in an error state. Stop `whatsapp-tray.exe` in Task Manager, then start the app again.            |
| The page asks for the QR code again                       | The phone removed the linked device, or the profile folder was deleted. Scan the QR code again.                                  |

## Limits

The main flows passed a manual test with a real WhatsApp login on 2026-12-01. The download support does not yet have a manual test. The known limits and the open items are in [TODO.md](TODO.md).

## Disclaimer

This project is not affiliated with, endorsed by, or connected to WhatsApp or Meta. WhatsApp is a trademark of its owner.

## License

[MIT](LICENSE)
