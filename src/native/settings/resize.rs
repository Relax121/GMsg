//! Settings use a uniform design scale. Physical monitor DPI stays separate
//! so a user resize cannot change the desktop notification renderer.
use super::*;
use design::{WINDOW_HEIGHT as H, WINDOW_WIDTH as W};
use windows::Win32::Storage::Xps::{PrintWindow, PW_CLIENTONLY};

pub(super) const LAYER_ID: i32 = 190;
pub(super) const SETTLE_TIMER: usize = 6;
const SETTLE_MS: u32 = 140;
// Top-down BGRA DIB, four bytes per pixel with no row padding.
const MAX_DRAG_PIXELS: i64 = 6 * 1024 * 1024 / 4;

// Keep exact client pixels, since the integer layout scale loses a few pixels
// on arbitrary drag sizes. Only rescale from this original when DPI changes.
#[derive(Clone, Copy)]
struct UserSize {
    client: SIZE,
    dpi: u32,
}

thread_local! {
    static LAST_SIZE: Cell<Option<UserSize>> = const { Cell::new(None) };
}

impl UserSize {
    fn at_dpi(self, dpi: u32) -> SIZE {
        let scale = |pixels: i32| {
            let original = i64::from(self.dpi);
            ((i64::from(pixels) * i64::from(dpi) + original / 2) / original) as i32
        };
        SIZE {
            cx: scale(self.client.cx),
            cy: scale(self.client.cy),
        }
    }
}

fn snapshot_size(width: i32, height: i32) -> SIZE {
    let pixels = i64::from(width) * i64::from(height);
    if pixels <= MAX_DRAG_PIXELS {
        return SIZE {
            cx: width,
            cy: height,
        };
    }
    let ratio = (MAX_DRAG_PIXELS as f64 / pixels as f64).sqrt();
    let cx = ((width as f64 * ratio) as i32).clamp(1, MAX_DRAG_PIXELS as i32);
    let cy = ((height as f64 * ratio) as i32).clamp(1, MAX_DRAG_PIXELS as i32 / cx);
    SIZE { cx, cy }
}

// One image per uninterrupted gesture. The live controls stay in place under
// this non-interactive child until we can lay them out at the final scale.
pub(super) struct DragLayer {
    hwnd: HWND,
    image: render::Bitmap,
    last_change: Instant,
}

impl DragLayer {
    unsafe fn new(parent: HWND) -> Option<Self> {
        let mut area = RECT::default();
        GetClientRect(parent, &mut area).ok()?;
        if area.right <= 0 || area.bottom <= 0 {
            return None;
        }
        let SIZE { cx, cy } = snapshot_size(area.right, area.bottom);
        let image = render::Bitmap::new(cx, cy).ok()?;
        let (dc, _) = image.surface();
        if cx == area.right && cy == area.bottom {
            if !PrintWindow(parent, dc, PW_CLIENTONLY).as_bool() {
                return None;
            }
        } else {
            // Downsample directly from our own client DC, including children.
            // Never allocate an intermediate full-size DIB or use a desktop DC.
            if parent.is_invalid() || !IsWindowVisible(parent).as_bool() {
                return None;
            }
            let source = GetDCEx(parent, HRGN::default(), DCX_CACHE);
            if source.is_invalid() {
                return None;
            }
            let _ = SetStretchBltMode(dc, HALFTONE);
            let _ = SetBrushOrgEx(dc, 0, 0, None);
            let copied = StretchBlt(
                dc,
                0,
                0,
                cx,
                cy,
                source,
                0,
                0,
                area.right,
                area.bottom,
                SRCCOPY,
            );
            ReleaseDC(parent, source);
            if !copied.as_bool() {
                return None;
            }
        }
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_NOPARENTNOTIFY,
            PAGE_CLASS,
            None,
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            area.right,
            area.bottom,
            parent,
            HMENU(LAYER_ID as *mut _),
            instance(),
            None,
        )
        .ok()?;
        Some(Self {
            hwnd,
            image,
            last_change: Instant::now(),
        })
    }

    unsafe fn paint(&self, dc: HDC, area: RECT) {
        let (source, size) = self.image.surface();
        let saved = SaveDC(dc);
        let _ = SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        let _ = StretchBlt(
            dc,
            0,
            0,
            area.right,
            area.bottom,
            source,
            0,
            0,
            size.cx,
            size.cy,
            SRCCOPY,
        );
        let _ = RestoreDC(dc, saved);
    }
}

pub(super) unsafe fn layer_message(
    parent: HWND,
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT | WM_PRINTCLIENT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT {
                BeginPaint(hwnd, &mut paint)
            } else {
                HDC(w.0 as *mut _)
            };
            let mut area = RECT::default();
            let _ = GetClientRect(hwnd, &mut area);
            if let Some(panel) = (GetWindowLongPtrW(parent, GWLP_USERDATA) as *const Panel).as_ref()
            {
                if let Ok(layer) = panel.drag_layer.try_borrow() {
                    if let Some(layer) = layer.as_ref() {
                        layer.paint(dc, area);
                    }
                }
            }
            if msg == WM_PAINT {
                let _ = EndPaint(hwnd, &paint);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

fn size(dpi: u32) -> SIZE {
    SIZE {
        cx: px(W, dpi),
        cy: px(H, dpi),
    }
}

fn fit(width: i32, height: i32) -> u32 {
    ((width * 96 / W).min(height * 96 / H)).max(1) as u32
}

pub(super) fn client_scale(width: i32, height: i32) -> u32 {
    ((width * 96 + W / 2) / W)
        .min((height * 96 + H / 2) / H)
        .max(1) as u32
}

pub(super) unsafe fn initial_bounds(restore: bool) -> RECT {
    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    let Some((work, dpi)) = super::super::monitor_area(monitor) else {
        return rect(0, 0, W, H);
    };
    let width = work.right - work.left;
    let height = work.bottom - work.top;
    let dpi = dpi.max(96);
    let preferred = if restore { LAST_SIZE.get() } else { None };
    let requested = preferred.map_or_else(|| size(dpi), |saved| saved.at_dpi(dpi));
    // A smaller work area is temporary. Do not replace the user's preference.
    let SIZE { cx, cy } = if requested.cx > width || requested.cy > height {
        size(fit(width, height))
    } else {
        requested
    };
    let x = work.left + (width - cx) / 2;
    let y = work.top + (height - cy) / 2;
    rect(x, y, x + cx, y + cy)
}

unsafe fn work_area(monitor: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(monitor, &mut info)
        .as_bool()
        .then_some(info.rcWork)
}

pub(super) unsafe fn edge(hwnd: HWND, point: POINT, dpi: u32) -> Option<u32> {
    let mut bounds = RECT::default();
    GetClientRect(hwnd, &mut bounds).ok()?;
    let grip = px(6, dpi);
    let corner = px(15, dpi);
    let x = point.x;
    let y = point.y;
    let right = bounds.right - x;
    let bottom = bounds.bottom - y;
    if x.min(right) >= grip && y.min(bottom) >= grip {
        return None;
    }
    Some(if x < corner && y < corner {
        HTTOPLEFT
    } else if right <= corner && y < corner {
        HTTOPRIGHT
    } else if x < corner && bottom <= corner {
        HTBOTTOMLEFT
    } else if right <= corner && bottom <= corner {
        HTBOTTOMRIGHT
    } else if x < grip {
        HTLEFT
    } else if right <= grip {
        HTRIGHT
    } else if y < grip {
        HTTOP
    } else {
        HTBOTTOM
    })
}

impl Panel {
    pub(super) unsafe fn track_limits(&self, hwnd: HWND, info: &mut MINMAXINFO) {
        let available = work_area(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST))
            .map_or(384, |area| {
                fit(area.right - area.left, area.bottom - area.top)
            });
        let min = size((self.monitor_dpi.get() * 5 / 6).min(available));
        let max = size(available);
        info.ptMinTrackSize = POINT {
            x: min.cx,
            y: min.cy,
        };
        info.ptMaxTrackSize = POINT {
            x: max.cx,
            y: max.cy,
        };
    }

    pub(super) unsafe fn begin_resize(&self, hwnd: HWND) {
        let mut client = RECT::default();
        if GetClientRect(hwnd, &mut client).is_ok() {
            self.resize_origin.set(SIZE {
                cx: client.right,
                cy: client.bottom,
            });
        }
    }

    pub(super) unsafe fn remember_size(&self, hwnd: HWND) {
        if self.controller.is_invalid() || IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
            return;
        }
        let mut bounds = RECT::default();
        if GetClientRect(hwnd, &mut bounds).is_err() || bounds.right <= 0 || bounds.bottom <= 0 {
            return;
        }
        // Windows sends WM_EXITSIZEMOVE for moves and cancelled drags too.
        let origin = self.resize_origin.get();
        if bounds.right == origin.cx && bounds.bottom == origin.cy {
            return;
        }
        LAST_SIZE.set(Some(UserSize {
            client: SIZE {
                cx: bounds.right,
                cy: bounds.bottom,
            },
            dpi: self.monitor_dpi.get(),
        }));
    }

    pub(super) unsafe fn constrain(&self, hwnd: HWND, edge: u32, bounds: &mut RECT) {
        let origin = self.resize_origin.get();
        let w = bounds.right - bounds.left;
        let h = bounds.bottom - bounds.top;
        // Project corner motion onto the design's diagonal. Switching between
        // dominant axes mid-drag causes abrupt changes when they cross.
        let requested = match edge {
            WMSZ_LEFT | WMSZ_RIGHT => w,
            WMSZ_TOP | WMSZ_BOTTOM => (h * W + H / 2) / H,
            _ => {
                let delta = (w - origin.cx) as f64 * W as f64 + (h - origin.cy) as f64 * H as f64;
                origin.cx + (delta * W as f64 / (W * W + H * H) as f64).round() as i32
            }
        };
        let work = work_area(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
        let maximum = work
            .map_or(W * 4, |area| {
                (area.right - area.left).min((area.bottom - area.top) * W / H)
            })
            .max(1);
        let minimum = px(W, self.monitor_dpi.get() * 5 / 6).min(maximum);
        let width = requested.clamp(minimum, maximum);
        let height = (width * H + W / 2) / W;
        let left = matches!(edge, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT);
        let top = matches!(edge, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT);
        if left {
            bounds.left = bounds.right - width;
        } else {
            bounds.right = bounds.left + width;
        }
        if top {
            bounds.top = bounds.bottom - height;
        } else {
            bounds.bottom = bounds.top + height;
        }
        if let Some(work) = work {
            keep_visible(bounds, work);
        }
        // WM_ENTERSIZEMOVE also fires for ordinary moves. Only allocate a
        // surface once Windows actually proposes a different size.
        if self.drag_layer.borrow().is_none() && !self.resize_fallback.get() {
            let mut current = RECT::default();
            if GetClientRect(hwnd, &mut current).is_ok()
                && (current.right != width || current.bottom != height)
            {
                if let Some(layer) = DragLayer::new(hwnd) {
                    self.drag_layer.replace(Some(layer));
                } else {
                    self.resize_fallback.set(true);
                }
            }
        }
    }

    unsafe fn stretch_layer(&self, hwnd: HWND, bounds: RECT) -> bool {
        let child = {
            let mut layer = self.drag_layer.borrow_mut();
            let Some(layer) = layer.as_mut() else {
                return false;
            };
            layer.last_change = Instant::now();
            layer.hwnd
        };
        if SetWindowPos(
            child,
            HWND_TOP,
            0,
            0,
            bounds.right,
            bounds.bottom,
            SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_SHOWWINDOW | SWP_NOREDRAW,
        )
        .is_err()
        {
            self.resize_fallback.set(true);
            self.finish_resize(hwnd);
            return false;
        }
        // Coalesce mouse events through the window's update region. Each
        // paint samples the original image once, never the previous frame.
        let _ = InvalidateRect(child, None, false);
        SetTimer(hwnd, SETTLE_TIMER, SETTLE_MS, None);
        true
    }

    pub(super) unsafe fn settle_resize(&self, hwnd: HWND) {
        // A WM_TIMER can already be queued when the next size resets it.
        if self
            .drag_layer
            .borrow()
            .as_ref()
            .is_some_and(|layer| layer.last_change.elapsed().as_millis() < SETTLE_MS as u128)
        {
            return;
        }
        self.finish_resize(hwnd);
    }

    pub(super) unsafe fn finish_resize(&self, hwnd: HWND) {
        let _ = KillTimer(hwnd, SETTLE_TIMER);
        let Some(layer) = self.drag_layer.take() else {
            return;
        };
        // Keep the layer above the controls until they all have their final
        // font and geometry. Then reveal the freshly rendered native page.
        // The child already displays the last frame; it no longer needs the DIB.
        drop(layer.image);
        self.resized(hwnd);
        let _ = DestroyWindow(layer.hwnd);
        let _ = RedrawWindow(
            hwnd,
            None,
            None,
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_NOERASE | RDW_UPDATENOW,
        );
    }

    pub(super) unsafe fn resized(&self, hwnd: HWND) {
        let mut bounds = RECT::default();
        if GetClientRect(hwnd, &mut bounds).is_err() || bounds.right <= 0 || bounds.bottom <= 0 {
            return;
        }
        if self.stretch_layer(hwnd, bounds) {
            return;
        }
        let dpi = client_scale(bounds.right, bounds.bottom);
        if self.dpi.replace(dpi) != dpi {
            smooth::release();
            self.layout(hwnd);
        } else {
            let _ = InvalidateRect(hwnd, None, false);
        }
    }

    pub(super) unsafe fn change_monitor(&self, hwnd: HWND, dpi: u32, suggested: &RECT) {
        self.finish_resize(hwnd);
        let old = self.monitor_dpi.replace(dpi);
        let scale = (self.dpi.get() * dpi + old / 2) / old;
        let work = work_area(MonitorFromRect(suggested, MONITOR_DEFAULTTONEAREST));
        let max = work.map_or(scale, |area| {
            fit(area.right - area.left, area.bottom - area.top)
        });
        let SIZE { cx, cy } = size(scale.min(max));
        let mut bounds = rect(
            suggested.left,
            suggested.top,
            suggested.left + cx,
            suggested.top + cy,
        );
        if let Some(work) = work {
            keep_visible(&mut bounds, work);
        }
        let _ = SetWindowPos(
            hwnd,
            None,
            bounds.left,
            bounds.top,
            cx,
            cy,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        self.begin_resize(hwnd);
    }
}

fn keep_visible(bounds: &mut RECT, work: RECT) {
    let w = bounds.right - bounds.left;
    let h = bounds.bottom - bounds.top;
    let x = bounds
        .left
        .clamp(work.left, (work.right - w).max(work.left));
    let y = bounds.top.clamp(work.top, (work.bottom - h).max(work.top));
    *bounds = rect(x, y, x + w, y + h);
}
