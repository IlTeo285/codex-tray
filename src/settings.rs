use crate::profile::{self, Result, Settings};
use std::{path::PathBuf, ptr};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

const URL: i32 = 201;
const TOKEN: i32 = 203;

struct Dialog {
    dir: PathBuf,
    saved: Option<Settings>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn field(hwnd: HWND, id: i32) -> String {
    unsafe {
        let mut buf = vec![0; GetWindowTextLengthW(GetDlgItem(hwnd, id)) as usize + 1];
        let len = GetDlgItemTextW(hwnd, id, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

unsafe extern "system" fn dialog(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe {
        match msg {
            WM_INITDIALOG => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, l);
                let state = &*(l as *const Dialog);
                if let Some(s) = &state.saved {
                    for (id, v) in [(URL, &s.url), (TOKEN, &s.token)] {
                        SetDlgItemTextW(hwnd, id, wide(v).as_ptr());
                    }
                }
                1
            }
            WM_COMMAND if w as u16 == IDOK as u16 => {
                let state = &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Dialog);
                let settings = Settings {
                    url: field(hwnd, URL).trim().to_owned(),
                    token: field(hwnd, TOKEN),
                };
                match settings.save(&state.dir) {
                    Ok(()) => {
                        EndDialog(hwnd, 1);
                    }
                    Err(e) => {
                        MessageBoxW(
                            hwnd,
                            wide(&e.to_string()).as_ptr(),
                            wide("Impostazioni proxy").as_ptr(),
                            MB_ICONERROR,
                        );
                    }
                }
                1
            }
            WM_CLOSE | WM_COMMAND if msg == WM_CLOSE || w as u16 == IDCANCEL as u16 => {
                EndDialog(hwnd, 0);
                1
            }
            _ => 0,
        }
    }
}

pub fn open() -> Result<()> {
    let instance = single_instance::SingleInstance::new("CodexAmbientiSettings")?;
    if !instance.is_single() {
        unsafe {
            let hwnd = FindWindowW(ptr::null(), wide("Impostazioni proxy").as_ptr());
            if !hwnd.is_null() {
                SetForegroundWindow(hwnd);
            }
        }
        return Ok(());
    }
    let dir = profile::data_dir()?;
    let mut state = Dialog {
        saved: Settings::load(&dir)?,
        dir,
    };
    let result = unsafe {
        DialogBoxParamW(
            GetModuleHandleW(ptr::null()),
            101 as *const u16,
            ptr::null_mut(),
            Some(dialog),
            &mut state as *mut _ as LPARAM,
        )
    };
    if result == -1 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
