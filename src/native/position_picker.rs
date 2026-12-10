use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::{COLORREF, E_FAIL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::*},
    },
};

use super::{
    instance, listener::Notice, monitor_area, point_with_offset, render, ui_font, wide,
    POSITION_PICKED,
};
use crate::core::{self, Anchor, Config, Point, Rect};
use crate::design;
use crate::design::Language;

pub(super) const CLASS: PCWSTR = w!("GMsg.PositionPicker");
pub(super) const CLOSED: u32 = WM_APP + 20;

pub(super) unsafe fn show(
    owner: HWND,
    config: Config,
    monitor: HMONITOR,
    saved_offset: Option<Point>,
    light: bool,
    language: Language,
) -> Result<HWND> {
    let area = monitor_area(monitor).ok_or(E_FAIL)?;
    let (work, _) = area;
    let title = wide(design::POSITION_PICK_TITLE.get(language));
    let window = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        CLASS,
        PCWSTR(title.as_ptr()),
        WS_POPUP,
        work.left,
        work.top,
        work.right - work.left,
        work.bottom - work.top,
        owner,
        None,
        instance(),
        None,
    )?;
    let create_preview = || -> Result<Preview> {
        SetLayeredWindowAttributes(window, COLORREF(0), 155, LWA_ALPHA)?;
        let mut preview = Preview::new(window, config, light, area, language)?;
        let offset = saved_offset.filter(|_| config.anchor == Anchor::Custom);
        preview.display(offset)?;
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
    language: Language,
    work: Rect,
    dpi: u32,
    rendered: Option<(i32, i32, u32)>,
    last_pointer: Option<Point>,
}

impl Preview {
    unsafe fn new(
        picker: HWND,
        config: Config,
        light: bool,
        (work, dpi): (Rect, u32),
        language: Language,
    ) -> Result<Self> {
        let canvas = render::Canvas::new()?;
        let title = wide(design::POSITION_PREVIEW_TITLE.get(language));
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
            render::CLASS,
            PCWSTR(title.as_ptr()),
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
            language,
            work,
            dpi,
            rendered: None,
            last_pointer: None,
        })
    }

    fn display(&mut self, offset: Option<Point>) -> Result<()> {
        let (work, dpi) = (self.work, self.dpi);
        let place = match offset {
            Some(offset) => {
                core::custom_placement(self.config, work, dpi, 0, point_with_offset(work, offset))
            }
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
                .paint(place, dpi, self.style, &Notice::sample(0, self.language))?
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

unsafe fn pointer_offset(hwnd: HWND, packed: LPARAM, work: Rect) -> Option<Point> {
    let mut offset = POINT {
        x: i32::from(packed.0 as i16),
        y: i32::from((packed.0 >> 16) as i16),
    };
    let width = work.right - work.left;
    let height = work.bottom - work.top;
    if (width > i32::from(i16::MAX) || height > i32::from(i16::MAX))
        && (GetCursorPos(&mut offset).is_err() || !ScreenToClient(hwnd, &mut offset).as_bool())
    {
        return None;
    }
    (offset.x >= 0 && offset.x < width && offset.y >= 0 && offset.y < height).then_some(Point {
        x: offset.x,
        y: offset.y,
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
            let preview = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Preview;
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            let brush = HBRUSH(GetStockObject(BLACK_BRUSH).0);
            FillRect(dc, &paint.rcPaint, brush);
            if let Some(preview) = preview.as_ref() {
                let mut hint = RECT {
                    left: 0,
                    right: preview.work.right - preview.work.left,
                    top: core::px(30, preview.dpi),
                    bottom: core::px(70, preview.dpi),
                };
                let _ = SetBkMode(dc, TRANSPARENT);
                let _ = SetTextColor(dc, COLORREF(0x00ffffff));
                let font = ui_font(
                    design::SETTINGS_FONT,
                    preview.dpi,
                    400,
                    design::UI_TEXT_FACE,
                );
                let previous = SelectObject(dc, font);
                DrawTextW(
                    dc,
                    &mut wide(design::POSITION_PICK_HINT.get(preview.language)),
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
            if let Some(preview) = preview.as_mut() {
                if let Some(offset) = pointer_offset(hwnd, lparam, preview.work) {
                    if preview.last_pointer != Some(offset) && preview.display(Some(offset)).is_ok()
                    {
                        preview.last_pointer = Some(offset);
                    }
                }
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let preview = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Preview;
            if let Some(point) = preview
                .as_ref()
                .and_then(|preview| pointer_offset(hwnd, lparam, preview.work))
            {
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
