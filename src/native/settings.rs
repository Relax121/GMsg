use std::mem::size_of;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{CreateFontW, DeleteObject, DEFAULT_CHARSET, FW_NORMAL, HFONT},
        System::SystemServices::SS_RIGHT,
        UI::{Controls::*, HiDpi::*, WindowsAndMessaging::*},
    },
};

use super::{instance, wide, CHANGED, CLOSED_SETTINGS, REQUEST_ACCESS, SEND_DEMO};
use crate::core::{px, Anchor, Config};

pub const CLASS: PCWSTR = w!("GlanceNotify.Settings");
const TRACK: [u16; 3] = [100, 101, 102];
const DENSITY: u16 = 110;
const POSITION: u16 = 111;
const ACCESS: u16 = 120;
const DEMO: u16 = 121;
const STATUS: u16 = 122;
const TBM_GETPOS: u32 = WM_USER;

struct Panel {
    controller: HWND,
    dpi: u32,
    font: HFONT,
    children: [HWND; 15],
    count: usize,
}

struct Initial {
    controller: HWND,
    config: Config,
    status: &'static str,
}

pub fn show(controller: HWND, config: Config, status: &'static str) -> windows::core::Result<HWND> {
    unsafe {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        let _ = InitCommonControlsEx(&controls);
        let mut initial = Initial {
            controller,
            config,
            status,
        };
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("掠影 · 通知设置"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            500,
            460,
            None,
            None,
            instance(),
            Some((&mut initial as *mut Initial).cast()),
        )
    }
}

pub fn set_status(window: HWND, text: &str) {
    unsafe {
        if let Ok(label) = GetDlgItem(window, STATUS as i32) {
            let value = wide(text);
            let _ = SetWindowTextW(label, PCWSTR(value.as_ptr()));
        }
    }
}

pub unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let create = &*(lparam.0 as *const CREATESTRUCTW);
        let initial = &*(create.lpCreateParams as *const Initial);
        let mut panel = Box::new(Panel {
            controller: initial.controller,
            dpi: GetDpiForWindow(hwnd).max(96),
            font: HFONT::default(),
            children: [HWND::default(); 15],
            count: 0,
        });
        if panel.populate(hwnd, initial).is_err() {
            return LRESULT(-1);
        }
        panel.layout(hwnd, None);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(panel) as isize);
        return LRESULT(0);
    }
    let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Panel;
    if pointer.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_DPICHANGED => {
            (*pointer).dpi = (wparam.0 as u32 & 0xffff).max(96);
            (*pointer).layout(hwnd, (lparam.0 as *const RECT).as_ref());
        }
        WM_HSCROLL => {
            let source = HWND(lparam.0 as *mut _);
            if !source.is_invalid() && TRACK.contains(&(GetDlgCtrlID(source) as u16)) {
                let action = if wparam.0 & 0xffff == TB_THUMBTRACK as usize {
                    1
                } else {
                    2
                };
                (*pointer).changed(hwnd, action);
            }
        }
        WM_COMMAND => {
            let id = wparam.0 as u16;
            let event = (wparam.0 >> 16) as u16;
            match id {
                DENSITY | POSITION if event == CBN_SELCHANGE as u16 => (*pointer).changed(hwnd, 2),
                ACCESS if event == BN_CLICKED as u16 => {
                    let _ =
                        PostMessageW((*pointer).controller, REQUEST_ACCESS, WPARAM(0), LPARAM(0));
                }
                DEMO if event == BN_CLICKED as u16 => {
                    let _ = PostMessageW((*pointer).controller, SEND_DEMO, WPARAM(0), LPARAM(0));
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let panel = Box::from_raw(pointer);
            let _ = PostMessageW(
                panel.controller,
                CLOSED_SETTINGS,
                WPARAM(hwnd.0 as usize),
                LPARAM(0),
            );
            drop(panel);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

impl Panel {
    unsafe fn populate(&mut self, hwnd: HWND, initial: &Initial) -> windows::core::Result<()> {
        let config = initial.config;
        for (index, (title, min, max, value)) in [
            ("卡片宽度", 200, 480, config.width),
            ("停留时长", 2, 8, config.seconds),
            ("背景不透明度", 40, 100, config.opacity),
        ]
        .into_iter()
        .enumerate()
        {
            self.add(hwnd, w!("STATIC"), title, WINDOW_STYLE(0), 0)?;
            let track = self.add(
                hwnd,
                TRACKBAR_CLASSW,
                "",
                WS_TABSTOP | WINDOW_STYLE(TBS_NOTICKS),
                TRACK[index],
            )?;
            SendMessageW(track, TBM_SETRANGEMIN, WPARAM(0), LPARAM(min));
            SendMessageW(track, TBM_SETRANGEMAX, WPARAM(0), LPARAM(max));
            SendMessageW(track, TBM_SETPOS, WPARAM(1), LPARAM(value as isize));
            self.add(hwnd, w!("STATIC"), "", WINDOW_STYLE(SS_RIGHT.0), 0)?;
        }
        let combo = WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32);
        for (id, label, options, selected) in [
            (
                DENSITY,
                "排版",
                &["紧凑双行", "极简单行"][..],
                usize::from(config.single),
            ),
            (
                POSITION,
                "位置",
                &["右下角", "左下角", "右上角", "左上角", "顶部居中"][..],
                config.anchor as usize,
            ),
        ] {
            self.add(hwnd, w!("STATIC"), label, WINDOW_STYLE(0), 0)?;
            let control = self.add(hwnd, w!("COMBOBOX"), "", combo, id)?;
            for option in options {
                let option = wide(option);
                SendMessageW(
                    control,
                    CB_ADDSTRING,
                    WPARAM(0),
                    LPARAM(option.as_ptr() as isize),
                );
            }
            SendMessageW(control, CB_SETCURSEL, WPARAM(selected), LPARAM(0));
        }
        self.add(hwnd, w!("BUTTON"), "发送样张", WS_TABSTOP, DEMO)?;
        self.add(hwnd, w!("BUTTON"), "通知访问", WS_TABSTOP, ACCESS)?;
        // The status is outside the indexed layout because it is also updated by the listener.
        let status = wide(initial.status);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            PCWSTR(status.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            0,
            0,
            hwnd,
            HMENU(STATUS as usize as *mut _),
            HINSTANCE::default(),
            None,
        )?;
        self.values(config);
        Ok(())
    }

    unsafe fn add(
        &mut self,
        parent: HWND,
        class: PCWSTR,
        title: &str,
        style: WINDOW_STYLE,
        id: u16,
    ) -> windows::core::Result<HWND> {
        let title = wide(title);
        let child = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            PCWSTR(title.as_ptr()),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            parent,
            HMENU(id as usize as *mut _),
            HINSTANCE::default(),
            None,
        )?;
        self.children[self.count] = child;
        self.count += 1;
        Ok(child)
    }

    unsafe fn layout(&mut self, hwnd: HWND, suggested: Option<&RECT>) {
        let scale = |value| px(value, self.dpi);
        let font = CreateFontW(
            -scale(15),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            0,
            0,
            5,
            0,
            w!("Microsoft YaHei UI"),
        );
        let bounds = [
            (20, 20, 130, 22),
            (20, 43, 365, 29),
            (390, 45, 62, 22),
            (20, 83, 130, 22),
            (20, 106, 365, 29),
            (390, 108, 62, 22),
            (20, 146, 130, 22),
            (20, 169, 365, 29),
            (390, 171, 62, 22),
            (20, 224, 56, 25),
            (82, 217, 140, 150),
            (245, 224, 52, 25),
            (302, 217, 150, 185),
            (20, 279, 102, 32),
            (132, 279, 102, 32),
        ];
        let place = |control, (x, y, width, height)| {
            let _ = MoveWindow(
                control,
                scale(x),
                scale(y),
                scale(width),
                scale(height),
                true,
            );
            SendMessageW(control, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        };
        for (index, bounds) in bounds.into_iter().enumerate() {
            place(self.children[index], bounds);
        }
        if let Ok(status) = GetDlgItem(hwnd, STATUS as i32) {
            place(status, (20, 326, 432, 42));
        }
        if !self.font.is_invalid() {
            let _ = DeleteObject(self.font);
        }
        self.font = font;
        let mut area = RECT {
            left: 0,
            top: 0,
            right: scale(472),
            bottom: scale(377),
        };
        let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
        let _ = AdjustWindowRectExForDpi(
            &mut area,
            style,
            false,
            WINDOW_EX_STYLE::default(),
            self.dpi,
        );
        let (x, y, flags) = match suggested {
            Some(suggested) => (suggested.left, suggested.top, SWP_NOZORDER | SWP_NOACTIVATE),
            None => (0, 0, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE),
        };
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            area.right - area.left,
            area.bottom - area.top,
            flags,
        );
    }

    unsafe fn changed(&self, hwnd: HWND, action: isize) {
        let position = |index: u16, message| {
            let control = GetDlgItem(hwnd, index as i32).unwrap_or_default();
            SendMessageW(control, message, WPARAM(0), LPARAM(0)).0 as i32
        };
        let config = Config {
            width: position(TRACK[0], TBM_GETPOS),
            seconds: position(TRACK[1], TBM_GETPOS),
            opacity: position(TRACK[2], TBM_GETPOS),
            single: position(DENSITY, CB_GETCURSEL) == 1,
            anchor: Anchor::ALL
                .get(position(POSITION, CB_GETCURSEL) as usize)
                .copied()
                .unwrap_or(Anchor::BottomRight),
        };
        self.values(config);
        let _ = PostMessageW(
            self.controller,
            CHANGED,
            WPARAM(config.encode() as usize),
            LPARAM(action),
        );
    }

    unsafe fn values(&self, config: Config) {
        for (index, text) in [
            format!("{} DIP", config.width),
            format!("{} 秒", config.seconds),
            format!("{}%", config.opacity),
        ]
        .into_iter()
        .enumerate()
        {
            let text = wide(&text);
            let _ = SetWindowTextW(self.children[index * 3 + 2], PCWSTR(text.as_ptr()));
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        if !self.font.is_invalid() {
            unsafe {
                let _ = DeleteObject(self.font);
            }
        }
    }
}
