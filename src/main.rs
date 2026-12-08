#![windows_subsystem = "windows"]

mod profile;
mod settings;

use gpui::{
    App, Application, Context, FocusHandle, KeyDownEvent, Render, Window, WindowKind,
    WindowOptions, div, prelude::*, px, rgb,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use single_instance::SingleInstance;
use std::{
    error::Error,
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr,
};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            HWND_TOPMOST, MB_ICONERROR, MessageBoxW, SW_HIDE, SWP_SHOWWINDOW, SetForegroundWindow,
            SetWindowPos, ShowWindow,
        },
    },
};

const CODEX_SHORTCUT: &str = "Codex - Modalita abituale.lnk";
const FOUNDRY_SHORTCUT: &str = "Codex - Modalita Foundry.lnk";

fn open_shortcut(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("Collegamento mancante: {}", path.display()));
    }
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // ShellExecute preserves the shortcut's arguments and working directory.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        return Err(format!(
            "Impossibile aprire {} (errore {result}).",
            path.display()
        ));
    }
    Ok(())
}

fn configured_environment(codex_dir: &Path) -> Option<&'static str> {
    let source = fs::read_to_string(codex_dir.join("config.toml")).ok()?;
    let config: toml::Table = toml::from_str(source.trim_start_matches('\u{feff}')).ok()?;
    match config.get("model_provider").and_then(toml::Value::as_str) {
        Some(profile::PROVIDER) => Some("proxy"),
        Some("foundry-desktop") => Some("foundry"),
        Some("vllm_lan" | "vllm-lan") => None,
        _ => Some("codex"),
    }
}

const SETTINGS: &str = "Impostazioni…";

fn show_error(message: &str) {
    message_box(message, MB_ICONERROR);
}

fn message_box(message: &str, flags: u32) {
    let wide = |text: &str| text.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide(message).as_ptr(),
            wide("Ambienti Codex").as_ptr(),
            flags,
        )
    };
}

fn hwnd(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window)
        .expect("Finestra GPUI")
        .as_raw()
    {
        RawWindowHandle::Win32(handle) => handle.hwnd.get() as HWND,
        _ => unreachable!("Windows tray"),
    }
}

struct Menu {
    desktop: Option<PathBuf>,
    items: Vec<&'static str>,
    codex_dir: PathBuf,
    active: Option<&'static str>,
    selected: usize,
    focus: FocusHandle,
}

impl Menu {
    fn show(&mut self, position: POINT, window: &mut Window, cx: &mut Context<Self>) {
        self.active = configured_environment(&self.codex_dir);
        self.selected = self
            .items
            .iter()
            .position(|item| {
                matches!(
                    (*item, self.active),
                    ("Proxy", Some("proxy")) | ("Foundry", Some("foundry"))
                )
            })
            .unwrap_or(0);
        self.focus.focus(window);
        cx.notify();

        // Tray events use physical screen coordinates. Keep the popup inside
        // the work area of the clicked monitor, including mixed-DPI desktops.
        unsafe {
            let monitor = MonitorFromPoint(position, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as _,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return;
            }
            let (mut dx, mut dy) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let area = info.rcWork;
            let width = (200 * dx as i32 / 96).min(area.right - area.left);
            let height =
                ((26 + 32 * self.items.len() as i32) * dy as i32 / 96).min(area.bottom - area.top);
            let x = (position.x - width).clamp(area.left, area.right - width);
            let y = (position.y - height).clamp(area.top, area.bottom - height);
            let handle = hwnd(window);
            SetWindowPos(handle, HWND_TOPMOST, x, y, width, height, SWP_SHOWWINDOW);
            SetForegroundWindow(handle);
        }
    }

    fn hide(window: &Window) {
        // Closing GPUI's last window on Windows also ends the tray event loop.
        unsafe {
            ShowWindow(hwnd(window), SW_HIDE);
        }
    }

    fn choose(&self, index: usize, window: &Window, cx: &mut App) {
        Self::hide(window);
        let item = self.items[index];
        if item == "Esci" {
            cx.quit();
            return;
        }
        if let Err(error) = self.select(item) {
            show_error(&error.to_string());
        }
    }

    fn select(&self, item: &str) -> profile::Result<()> {
        let exe = std::env::current_exe()?;
        let data = profile::data_dir()?;
        if item == SETTINGS {
            std::process::Command::new(exe).arg("--settings").spawn()?;
            return Ok(());
        }
        if item == "Proxy" {
            let Some(settings) = profile::Settings::load(&data)? else {
                std::process::Command::new(exe).arg("--settings").spawn()?;
                return Ok(());
            };
            profile::activate(&self.codex_dir, &data, &settings, &exe)?;
        } else {
            profile::restore(&data)?;
            let name = if item == "Foundry" {
                FOUNDRY_SHORTCUT
            } else {
                CODEX_SHORTCUT
            };
            if let Some(link) = self
                .desktop
                .as_ref()
                .map(|d| d.join(name))
                .filter(|p| p.is_file())
            {
                open_shortcut(&link)?;
                return Ok(());
            }
        }
        message_box(
            "Profilo selezionato. Riapri Codex Desktop e avvia una nuova chat.",
            0x40,
        );
        Ok(())
    }
}

impl Render for Menu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut menu = div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(5.))
            .bg(rgb(0x202124))
            .font_family("Segoe UI")
            .text_color(rgb(0xf2f2f2))
            .text_size(px(14.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => Self::hide(window),
                    "enter" | "space" => this.choose(this.selected, window, cx),
                    "up" => {
                        this.selected = (this.selected + this.items.len() - 1) % this.items.len()
                    }
                    "down" => this.selected = (this.selected + 1) % this.items.len(),
                    _ => return,
                }
                cx.notify();
            }));
        for (index, label) in self.items.iter().copied().enumerate() {
            let checked = matches!(
                (label, self.active),
                ("Codex", Some("codex")) | ("Foundry", Some("foundry")) | ("Proxy", Some("proxy"))
            );
            if label == SETTINGS {
                menu = menu.child(div().h(px(1.)).my(px(3.)).bg(rgb(0x454649)));
            }
            menu = menu.child(
                div()
                    .id(label)
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .rounded_sm()
                    .cursor_pointer()
                    .when(index == self.selected, |row| row.bg(rgb(0x333539)))
                    .hover(|row| row.bg(rgb(0x43464b)))
                    .child(div().w(px(24.)).child(if checked { "✓" } else { "" }))
                    .child(label)
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.choose(index, window, cx)),
                    ),
            );
        }
        menu
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let instance = SingleInstance::new("CodexAmbientiTray")?;
    if !instance.is_single() {
        return Ok(());
    }
    let desktop = dirs::desktop_dir();
    let codex_dir = profile::codex_dir()?;
    let mut items = vec!["Codex", "Proxy"];
    if desktop
        .as_ref()
        .is_some_and(|d| d.join(FOUNDRY_SHORTCUT).is_file())
    {
        items.push("Foundry");
    }
    items.extend([SETTINGS, "Esci"]);
    let _tray = TrayIconBuilder::new()
        .with_tooltip("Ambienti Codex")
        .with_icon(Icon::from_resource(1, None)?)
        .build()?;
    let (tx, rx) = async_channel::unbounded();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            position,
            button: MouseButton::Left | MouseButton::Right,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = tx.try_send(POINT {
                x: position.x as i32,
                y: position.y as i32,
            });
        }
    }));

    Application::new().run(move |cx| {
        let options = WindowOptions {
            show: false,
            focus: false,
            kind: WindowKind::PopUp,
            titlebar: None,
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        };
        let menu = cx.open_window(options, |window, cx| {
            cx.new(|cx| {
                cx.observe_window_activation(window, |_, window, _| {
                    if !window.is_window_active() {
                        Menu::hide(window);
                    }
                })
                .detach();
                Menu {
                    desktop,
                    items,
                    codex_dir,
                    active: None,
                    selected: 0,
                    focus: cx.focus_handle(),
                }
            })
        });
        let menu = match menu {
            Ok(menu) => menu,
            Err(error) => {
                show_error(&error.to_string());
                cx.quit();
                return;
            }
        };
        cx.spawn(async move |cx| {
            while let Ok(position) = rx.recv().await {
                if menu
                    .update(cx, |menu, window, cx| menu.show(position, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    });
    Ok(())
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--auth-token") {
        let result = profile::data_dir().and_then(|dir| profile::Settings::load(&dir));
        if let Ok(Some(settings)) = result {
            if args.len() == 2 && args[1] == settings.url {
                println!("{}", settings.token);
                return;
            }
        }
        std::process::exit(1);
    }
    let result = match args.first().map(String::as_str) {
        None => run(),
        Some("--settings") => settings::open(),
        Some("--restore") => profile::data_dir().and_then(|data| profile::restore(&data)),
        _ => Err("Argomento non valido".into()),
    };
    if let Err(error) = result {
        show_error(&error.to_string());
        std::process::exit(1);
    }
}
