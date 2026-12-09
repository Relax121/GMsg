use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::{COLORREF, E_FAIL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::*},
    },
};

use super::{
    active_monitor, instance, listener::Notice, monitor_area, render, ui_font, wide,
    POSITION_PICKED,
};
use crate::core::{self, Anchor, Config, Point, Rect};
use crate::design;

pub(super) const CLASS: PCWSTR = w!("GMsg.PositionPicker");
pub(super) const CLOSED: u32 = WM_APP + 20;

pub(super) unsafe fn show(
    owner: HWND,
    config: Config,
    saved_position: Option<Point>,
    light: bool,
) -> Result<HWND> {
    let mut cursor = POINT::default();
    let opening_pointer = GetCursorPos(&mut cursor).ok().map(|()| Point {
        x: cursor.x,
        y: cursor.y,
    });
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
    let create_preview = || -> Result<Preview> {
        SetLayeredWindowAttributes(window, COLORREF(0), 155, LWA_ALPHA)?;
        let mut preview = Preview::new(window, config, light, opening_pointer)?;
        let position = saved_position.filter(|_| config.anchor == Anchor::Custom);
        let monitor = position.map_or_else(|| active_monitor(owner), monitor_at);
        preview.display(monitor, position)?;
        Ok(preview)
    };
    let preview = match create_preview() {
        Ok(preview) => preview,
        Err(error) => {
            let _ = DestroyWindow(window);
            return Err(error);
        }
    };
    let sample = preview.window;
    SetWindowLongPtrW(
        window,
        GWLP_USERDATA,
        Box::into_raw(Box::new(preview)) as isize,
    );
    let _ = ShowWindow(window, SW_SHOW);
    let _ = SetForegroundWindow(window);
    let _ = ShowWindow(sample, SW_SHOWNOACTIVATE);
    Ok(window)
}

struct Preview {
    window: HWND,
    canvas: render::Canvas,
    config: Config,
    style: render::CardStyle,
    area: Option<(HMONITOR, Rect, u32)>,
    rendered: Option<(i32, i32, u32)>,
    last_pointer: Option<Point>,
}

impl Preview {
    unsafe fn new(
        picker: HWND,
        config: Config,
        light: bool,
        last_pointer: Option<Point>,
    ) -> Result<Self> {
        let canvas = render::Canvas::new()?;
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
            render::CLASS,
            w!("GMsg · 位置预览"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            picker,
            None,
            instance(),
            None,
        )?;
        Ok(Self {
            window,
            canvas,
            config,
            style: render::CardStyle::new(config, light),
            area: None,
            rendered: None,
            last_pointer,
        })
    }

    fn display(&mut self, monitor: HMONITOR, point: Option<Point>) -> Result<()> {
        let (_, work, dpi) = match self.area {
            Some(area) if area.0 == monitor => area,
            _ => {
                let (work, dpi) = monitor_area(monitor).ok_or(E_FAIL)?;
                let area = (monitor, work, dpi);
                self.area = Some(area);
                area
            }
        };
        let place = match point {
            Some(point) => core::custom_placement(self.config, work, dpi, 0, point),
            None => core::placement(self.config, work, dpi, 0),
        };
        let key = (place.width, place.height, dpi);
        if self.rendered == Some(key) {
            // The bitmap is unchanged as the pointer moves within the same work area.
            unsafe {
                SetWindowPos(
                    self.window,
                    None,
                    place.x,
                    place.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                )?;
            }
        } else {
            self.canvas
                .paint(place, dpi, self.style, &Notice::sample(0))?
                .present(self.window, place.x, place.y, 255)?;
            self.rendered = Some(key);
        }
        Ok(())
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.window).as_bool() {
                let _ = DestroyWindow(self.window);
            }
        }
    }
}

fn monitor_at(point: Point) -> HMONITOR {
    unsafe {
        MonitorFromPoint(
            POINT {
                x: point.x,
                y: point.y,
            },
            MONITOR_DEFAULTTONEAREST,
        )
    }
}

unsafe fn pointer_on_screen(hwnd: HWND, packed: LPARAM) -> Option<Point> {
    let mut point = POINT {
        x: i32::from(packed.0 as i16),
        y: i32::from((packed.0 >> 16) as i16),
    };
    let large_desktop = GetSystemMetrics(SM_CXVIRTUALSCREEN) > i32::from(i16::MAX)
        || GetSystemMetrics(SM_CYVIRTUALSCREEN) > i32::from(i16::MAX);
    let located = if large_desktop {
        GetCursorPos(&mut point).is_ok()
    } else {
        ClientToScreen(hwnd, &mut point).as_bool()
    };
    located.then_some(Point {
        x: point.x,
        y: point.y,
    })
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
                let font = ui_font(
                    design::SETTINGS_FONT,
                    GetDpiForWindow(hwnd).max(96),
                    400,
                    design::UI_TEXT_FACE,
                );
                let previous = SelectObject(dc, font);
                DrawTextW(
                    dc,
                    &mut wide(design::POSITION_PICK_HINT),
                    &mut hint,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                SelectObject(dc, previous);
                let _ = DeleteObject(font);
            }
            let _ = EndPaint(hwnd, &paint);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let preview = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Preview;
            if let (Some(preview), Some(point)) =
                (preview.as_mut(), pointer_on_screen(hwnd, lparam))
            {
                if preview.last_pointer != Some(point)
                    && preview.display(monitor_at(point), Some(point)).is_ok()
                {
                    preview.last_pointer = Some(point);
                }
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            if let Some(point) = pointer_on_screen(hwnd, lparam) {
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
            let preview = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut Preview;
            if !preview.is_null() {
                drop(Box::from_raw(preview));
            }
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(owner, CLOSED, WPARAM(hwnd.0 as usize), LPARAM(0));
            }
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
