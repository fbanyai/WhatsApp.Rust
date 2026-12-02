#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::Value;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon as WindowIcon, Window, WindowBuilder};
use toast::Toasts;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon as TrayImage, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use url::Url;
use windows::Win32::Foundation::HWND;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, MB_ICONERROR, MB_OK, MessageBoxW,
};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;
use wry::http::Request;
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

mod download;
mod toast;

const APP_NAME: &str = "WhatsApp";
const APP_USER_MODEL_ID: &str = "WhatsAppTray.App";
const START_URL: &str = "https://web.whatsapp.com/";
const PAGE_HOST: &str = "web.whatsapp.com";
const NOTIFY_SCRIPT: &str = include_str!("notify.js");
const ICON_SIZE: u32 = 32;
const INSTANCE_MUTEX_NAME: &str = r"Local\WhatsAppTray.App.Instance";
const SHOW_EVENT_NAME: &str = r"Local\WhatsAppTray.App.Show";
const SIGNAL_RETRIES: u32 = 10;
const SIGNAL_RETRY_DELAY: Duration = Duration::from_millis(100);

enum UserEvent {
    Show,
    Quit,
    ToastClicked(u64, String),
    ShowToast {
        id: u64,
        nonce: String,
        tag: String,
        title: String,
        body: String,
    },
    CloseToast {
        id: u64,
        nonce: String,
        tag: String,
    },
    TitleChanged(String),
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        show_error(&error.to_string());
        std::process::exit(1);
    }
}

fn show_error(message: &str) {
    let text = wide(message);
    let title = wide(APP_NAME);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn os_error(function: &str) -> Box<dyn Error> {
    format!("{function} failed: {}", io::Error::last_os_error()).into()
}

fn is_second_instance() -> Result<bool, Box<dyn Error>> {
    let name = wide(INSTANCE_MUTEX_NAME);
    // The handle is never closed: the mutex must live as long as the process.
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if mutex.is_null() {
        return Err(os_error("CreateMutexW"));
    }
    Ok(io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32))
}

fn signal_first_instance() -> Result<(), Box<dyn Error>> {
    let name = wide(SHOW_EVENT_NAME);
    let mut event: HANDLE = std::ptr::null_mut();
    for _ in 0..SIGNAL_RETRIES {
        event = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
        if !event.is_null() {
            break;
        }
        thread::sleep(SIGNAL_RETRY_DELAY);
    }
    if event.is_null() {
        return Err(
            "WhatsApp is already running but does not respond. Close it and start it again.".into(),
        );
    }
    // Best effort: this call fails by design when this process may not set the foreground.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let result = if unsafe { SetEvent(event) } == 0 {
        Err(os_error("SetEvent"))
    } else {
        Ok(())
    };
    unsafe { CloseHandle(event) };
    result
}

fn listen_for_second_instance(proxy: EventLoopProxy<UserEvent>) -> Result<(), Box<dyn Error>> {
    let name = wide(SHOW_EVENT_NAME);
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
    if event.is_null() {
        return Err(os_error("CreateEventW"));
    }
    // A raw handle is not Send, so the thread gets its address as an integer.
    let event = event as isize;
    thread::spawn(move || {
        while unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } == 0 {
            if proxy.send_event(UserEvent::Show).is_err() {
                break;
            }
        }
    });
    Ok(())
}

fn run() -> Result<(), Box<dyn Error>> {
    if is_second_instance()? {
        return signal_first_instance();
    }
    let data_dir =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set")?)
            .join("whatsapp-tray");
    register_app_user_model_id()?;

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    listen_for_second_instance(proxy.clone())?;

    let window = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_inner_size(LogicalSize::new(1200.0, 800.0))
        .with_window_icon(Some(WindowIcon::from_rgba(
            icon_rgba(),
            ICON_SIZE,
            ICON_SIZE,
        )?))
        .build(&event_loop)?;

    let owner = HWND(window.hwnd() as *mut _);
    let mut web_context = WebContext::new(Some(data_dir));
    let ipc_proxy = proxy.clone();
    let title_proxy = proxy.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(START_URL)
        .with_initialization_script(NOTIFY_SCRIPT)
        .with_ipc_handler(move |request| handle_ipc(&request, &ipc_proxy))
        .with_document_title_changed_handler(move |title| {
            let _ = title_proxy.send_event(UserEvent::TitleChanged(title));
        })
        .with_navigation_handler(|url| open_if_external(&url))
        .with_download_started_handler(move |url, path| download::on_started(owner, url, path))
        .with_download_completed_handler(download::on_completed)
        .with_new_window_req_handler(|url, _features| {
            open_in_browser(&url);
            NewWindowResponse::Deny
        })
        .build(&window)?;

    let show_item = MenuItem::new("Show WhatsApp", true, None);
    let quit_item = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append_items(&[&show_item, &quit_item])?;
    let show_id = show_item.id().clone();
    let quit_id = quit_item.id().clone();

    let tray = TrayIconBuilder::new()
        .with_icon(TrayImage::from_rgba(icon_rgba(), ICON_SIZE, ICON_SIZE)?)
        .with_tooltip(APP_NAME)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;

    let mut toasts = Toasts::new(proxy.clone());
    let tray_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = tray_proxy.send_event(UserEvent::Show);
        }
    }));
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let message = if event.id == show_id {
            UserEvent::Show
        } else if event.id == quit_id {
            UserEvent::Quit
        } else {
            return;
        };
        let _ = proxy.send_event(message);
    })));

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => window.set_visible(false),
            Event::UserEvent(UserEvent::Show) => show_window(&window),
            Event::UserEvent(UserEvent::ToastClicked(id, nonce)) => {
                show_window(&window);
                if let Ok(nonce) = serde_json::to_string(&nonce) {
                    let _ = webview
                        .evaluate_script(&format!("window.__whatsappTrayClick({id}, {nonce})"));
                }
            }
            Event::UserEvent(UserEvent::ShowToast {
                id,
                nonce,
                tag,
                title,
                body,
            }) => toasts.show(id, &nonce, &tag, &title, &body),
            Event::UserEvent(UserEvent::CloseToast { id, nonce, tag }) => {
                toasts.close(id, &nonce, &tag)
            }
            Event::UserEvent(UserEvent::TitleChanged(title)) => {
                let _ = tray.set_tooltip(Some(tooltip_for_title(&title)));
            }
            Event::UserEvent(UserEvent::Quit) => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    })
}

fn register_app_user_model_id() -> Result<(), Box<dyn Error>> {
    let path = format!(r"Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}");
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(path)?;
    key.set_value("DisplayName", &APP_NAME)?;
    Ok(())
}

fn show_window(window: &Window) {
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

fn tooltip_for_title(title: &str) -> String {
    let unread = title
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .and_then(|(count, _)| count.parse::<u32>().ok())
        .filter(|count| *count > 0);
    match unread {
        Some(count) => format!("{APP_NAME} - {count} unread"),
        None => APP_NAME.to_owned(),
    }
}

fn is_whatsapp_host(host: &str) -> bool {
    ["whatsapp.com", "whatsapp.net"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

fn open_if_external(url: &str) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    if (matches!(parsed.scheme(), "https" | "http")
        && parsed.host_str().is_some_and(is_whatsapp_host))
        || download::is_page_blob(&parsed)
    {
        return true;
    }
    open_in_browser(url);
    false
}

fn open_in_browser(url: &str) {
    let is_web_url =
        Url::parse(url).is_ok_and(|parsed| matches!(parsed.scheme(), "https" | "http"));
    if is_web_url && let Err(error) = open::that(url) {
        eprintln!("Cannot open {url} in the default browser: {error}");
    }
}

fn handle_ipc(request: &Request<String>, proxy: &EventLoopProxy<UserEvent>) {
    let uri = request.uri();
    if uri.scheme_str() != Some("https") || uri.host() != Some(PAGE_HOST) {
        return;
    }
    let Ok(message) = serde_json::from_str::<Value>(request.body()) else {
        return;
    };
    let (Some(id), Some(nonce)) = (message["id"].as_u64(), message["nonce"].as_str()) else {
        return;
    };
    let text = |field: &str| message[field].as_str().unwrap_or_default().to_owned();
    let event = match message["type"].as_str() {
        Some("notification") => UserEvent::ShowToast {
            id,
            nonce: nonce.to_owned(),
            tag: text("tag"),
            title: text("title"),
            body: text("body"),
        },
        Some("close") => UserEvent::CloseToast {
            id,
            nonce: nonce.to_owned(),
            tag: text("tag"),
        },
        _ => return,
    };
    let _ = proxy.send_event(event);
}

fn icon_rgba() -> Vec<u8> {
    let center = (ICON_SIZE as f32 - 1.0) / 2.0;
    let radius = ICON_SIZE as f32 / 2.0 - 1.0;
    let mut pixels = Vec::with_capacity((ICON_SIZE * ICON_SIZE * 4) as usize);
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let distance = (dx * dx + dy * dy).sqrt();
            let pixel = if distance > radius {
                [0, 0, 0, 0]
            } else if distance < radius * 0.45 && distance > radius * 0.25 {
                [255, 255, 255, 255]
            } else {
                [37, 160, 82, 255]
            };
            pixels.extend_from_slice(&pixel);
        }
    }
    pixels
}
