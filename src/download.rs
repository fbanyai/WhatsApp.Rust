use std::path::{Path, PathBuf};

use url::{Origin, Url};
use windows::Win32::Foundation::{E_FAIL, ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FileSaveDialog, IFileSaveDialog,
    IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderItem, SIGDN_FILESYSPATH,
};
use windows::core::{HRESULT, PCWSTR};

use crate::{PAGE_HOST, is_whatsapp_host, wide};

const FALLBACK_FILE_NAME: &str = "download";
const MAX_NAME_CHARS: usize = 200;
const MAX_EXTENSION_CHARS: usize = 16;

/// True for a `blob:` URL that the page origin created.
pub fn is_page_blob(url: &Url) -> bool {
    url.scheme() == "blob"
        && url.origin()
            == Origin::Tuple(
                "https".to_owned(),
                url::Host::Domain(PAGE_HOST.to_owned()),
                443,
            )
}

fn is_allowed_source(url: &str) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    is_page_blob(&parsed)
        || (parsed.scheme() == "https" && parsed.host_str().is_some_and(is_whatsapp_host))
}

/// Keeps only the final component of the suggested name. The page controls it.
fn safe_file_name(suggested: &Path) -> String {
    let cleaned: String = suggested
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c < ' ' || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = limit_length(trim_dots_spaces(&cleaned));
    let name = trim_dots_spaces(&name);
    if name.is_empty() {
        return FALLBACK_FILE_NAME.to_owned();
    }
    if is_reserved_device_name(name) {
        return format!("_{name}");
    }
    name.to_owned()
}

fn trim_dots_spaces(name: &str) -> &str {
    name.trim_end_matches(['.', ' '])
}

/// Cuts the stem so the whole name has at most MAX_NAME_CHARS characters.
/// A short extension stays.
fn limit_length(name: &str) -> String {
    if name.chars().count() <= MAX_NAME_CHARS {
        return name.to_owned();
    }
    if let Some((stem, ext)) = name.rsplit_once('.')
        && !stem.is_empty()
        && ext.chars().count() <= MAX_EXTENSION_CHARS
    {
        let keep = MAX_NAME_CHARS - ext.chars().count() - 1;
        let stem: String = stem.chars().take(keep).collect();
        return format!("{}.{ext}", trim_dots_spaces(&stem));
    }
    name.chars().take(MAX_NAME_CHARS).collect()
}

fn is_reserved_device_name(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let base = base.trim_end_matches(' ');
    matches!(base, "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            base.strip_prefix(prefix)
                .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
        })
}

/// Shows the Save As dialog. Returns None when the user cancels or an error occurs.
fn choose_destination(owner: HWND, suggested: &str) -> Option<PathBuf> {
    match show_save_dialog(owner, suggested) {
        Ok(path) => Some(path),
        Err(error) if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => None,
        Err(error) => {
            eprintln!("Save dialog failed: {error}");
            None
        }
    }
}

fn show_save_dialog(owner: HWND, suggested: &str) -> windows::core::Result<PathBuf> {
    let dialog: IFileSaveDialog =
        unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)? };
    unsafe {
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT)?;
        let name = wide(suggested);
        dialog.SetFileName(PCWSTR(name.as_ptr()))?;
        // Windows remembers the last folder of the user. This only sets the first one.
        if let Ok(folder) =
            SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None)
        {
            let _ = dialog.SetDefaultFolder(&folder);
        }
        set_file_types(&dialog, suggested)?;
        dialog.Show(Some(owner))?;
        let item = dialog.GetResult()?;
        let display = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = display.to_string();
        CoTaskMemFree(Some(display.as_ptr().cast()));
        Ok(PathBuf::from(
            path.map_err(|_| windows::core::Error::from(E_FAIL))?,
        ))
    }
}

/// One filter for the extension of the name, plus all files.
unsafe fn set_file_types(dialog: &IFileSaveDialog, name: &str) -> windows::core::Result<()> {
    let Some((_, ext)) = name.rsplit_once('.') else {
        return Ok(());
    };
    let plain = !ext.is_empty()
        && ext
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+'));
    if !plain {
        return Ok(());
    }
    let label = wide(&format!("{} file (*.{ext})", ext.to_uppercase()));
    let pattern = wide(&format!("*.{ext}"));
    let all_label = wide("All files (*.*)");
    let all_pattern = wide("*.*");
    let default_ext = wide(ext);
    let types = [
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(pattern.as_ptr()),
        },
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(all_label.as_ptr()),
            pszSpec: PCWSTR(all_pattern.as_ptr()),
        },
    ];
    unsafe {
        dialog.SetFileTypes(&types)?;
        dialog.SetFileTypeIndex(1)?;
        dialog.SetDefaultExtension(PCWSTR(default_ext.as_ptr()))
    }
}

pub fn on_started(owner: HWND, url: String, path: &mut PathBuf) -> bool {
    if !is_allowed_source(&url) {
        return false;
    }
    match choose_destination(owner, &safe_file_name(path)) {
        Some(chosen) => {
            *path = chosen;
            true
        }
        None => false,
    }
}

pub fn on_completed(_url: String, path: Option<PathBuf>, success: bool) {
    if !success {
        match path {
            Some(path) => eprintln!("Download failed: {}", path.display()),
            None => eprintln!("Download failed"),
        }
    }
}
