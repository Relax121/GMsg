use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::*},
    },
};

use super::{instance, wide, POSITION_PICKED};
use crate::design;

pub(super) const CLASS: PCWSTR = w!("GMsg.PositionPicker");
pub(super) const CLOSED: u32 = WM_APP + 20;

pub(super) unsafe fn show(owner: HWND) -> Result<HWND> {
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        CLASS,
        w!("GMsg · 选择位置"),
        WS_POPUP,
        GetSystemMetrics(SM_XVIRTUALSCREEN),
        GetSystemMetrics(SM_YVIRTUALSCREEN),
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
        owner,
        None,
        instance(),
        None,
    )?;
    if let Err(error) = SetLayeredWindowAttributes(window, COLORREF(0), 155, LWA_ALPHA) {
        let _ = DestroyWindow(window);
        return Err(error);
    }
    let _ = ShowWindow(window, SW_SHOW);
    let _ = SetForegroundWindow(window);
    Ok(window)
}

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SETCURSOR => {
            if let Ok(cursor) = LoadCursorW(None, IDC_CROSS) {
                SetCursor(cursor);
                return LRESULT(1);
            }
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            let brush = HBRUSH(GetStockObject(BLACK_BRUSH).0);
            FillRect(dc, &paint.rcPaint, brush);
            let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(
                MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST),
                &mut info,
            )
            .as_bool()
            {
                let mut hint = RECT {
                    left: info.rcWork.left - left,
                    right: info.rcWork.right - left,
                    top: info.rcWork.top - top + 30,
                    bottom: info.rcWork.top - top + 70,
                };
                let _ = SetBkMode(dc, TRANSPARENT);
                let _ = SetTextColor(dc, COLORREF(0x00ffffff));
                let font = SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
                DrawTextW(
                    dc,
                    &mut wide(design::POSITION_PICK_HINT),
                    &mut hint,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                SelectObject(dc, font);
            }
            let _ = EndPaint(hwnd, &paint);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let mut point = POINT {
                x: i32::from(lparam.0 as i16),
                y: i32::from((lparam.0 >> 16) as i16),
            };
            let large_desktop = GetSystemMetrics(SM_CXVIRTUALSCREEN) > i32::from(i16::MAX)
                || GetSystemMetrics(SM_CYVIRTUALSCREEN) > i32::from(i16::MAX);
            let located = if large_desktop {
                GetCursorPos(&mut point).is_ok()
            } else {
                ClientToScreen(hwnd, &mut point).as_bool()
            };
            if located {
                if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                    let _ = PostMessageW(
                        owner,
                        POSITION_PICKED,
                        WPARAM(point.x as usize),
                        LPARAM(point.y as isize),
                    );
                }
            }
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_ACTIVATE if wparam.0 as u16 == WA_INACTIVE as u16 => {
            // Defer destruction until Windows has finished activating the next window.
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
        WM_KEYDOWN if wparam.0 == usize::from(VK_ESCAPE.0) => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_RBUTTONUP | WM_DISPLAYCHANGE | WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(owner, CLOSED, WPARAM(hwnd.0 as usize), LPARAM(0));
            }
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
