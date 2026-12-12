pub(super) mod frame;
use std::{
    cell::{OnceCell, RefCell},
    fs::File,
    io::Write,
    path::Path,
    ptr,
    rc::{Rc, Weak},
    slice,
};
use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, POINT, RECT, SIZE},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS},
        UI::WindowsAndMessaging::*,
    },
};

use super::listener::Notice;
use crate::core::{Config, Placement};
use crate::design;

pub const CLASS: PCWSTR = w!("GMsg.Card");
pub const CLOSE_SIZE: i32 = 20;
pub const CLOSE_INSET: i32 = 3;
const PRINT_FULL_CONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);

pub struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: SIZE,
}

impl Bitmap {
    pub(super) fn new(width: i32, height: i32) -> Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err(windows::core::Error::from_win32());
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = ptr::null_mut();
            let bitmap = match CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) => bitmap,
                Err(error) => {
                    let _ = DeleteDC(dc);
                    return Err(error);
                }
            };
            let old = SelectObject(dc, bitmap);
            Ok(Self {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                size: SIZE {
                    cx: width,
                    cy: height,
                },
            })
        }
    }

    // Complete any queued GDI draws before writing to the top-down DIB on the UI thread.
    pub(super) fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            slice::from_raw_parts_mut(
                self.bits.cast(),
                self.size.cx as usize * self.size.cy as usize,
            )
        }
    }

    pub(super) fn surface(&self) -> (HDC, SIZE) {
        (self.dc, self.size)
    }

    pub fn present(&self, hwnd: HWND, x: i32, y: i32, alpha: u8) -> Result<()> {
        let origin = POINT::default();
        let destination = POINT { x, y };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                Some(&destination),
                Some(&self.size),
                self.dc,
                Some(&origin),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    pub(super) fn preview_background(&mut self, base: u32, target: u32) {
        let w = self.size.cx as usize;
        let h = self.size.cy as usize;
        let pixels = unsafe { slice::from_raw_parts_mut(self.bits.cast::<u32>(), w * h) };
        for (y, row) in pixels.chunks_exact_mut(w).enumerate() {
            let fy = y as f32 / h as f32;
            for (x, pixel) in row.iter_mut().enumerate() {
                let fx = x as f32 / w as f32;
                let amount = ((fy - 0.15) * 2.0).clamp(0.0, 1.0);
                let shine =
                    (1.0 - ((fx - 0.82).powi(2) + (fy - 1.2).powi(2)) * 1.7).max(0.0) * 0.32;
                let channel = |shift: u32| {
                    let a = ((base >> shift) & 255) as f32;
                    let b = ((target >> shift) & 255) as f32;
                    let c = ((0x368aff_u32 >> shift) & 255) as f32;
                    let gradient = a + (b - a) * (fx * 0.72 + fy * 0.28);
                    ((a + ((gradient + (c - gradient) * shine) - a) * amount) as u32) << shift
                };
                *pixel = 0xff00_0000 | channel(0) | channel(8) | channel(16);
            }
        }
    }

    // Save only the narrow strip under the bar. The card's text is never rasterized on a bar tick.
    pub(super) fn progress(&mut self, saved: &mut Vec<u32>, dpi: u32, length: i32, color: u32) {
        let width = self.size.cx as usize;
        let inset = crate::core::px(10, dpi) as usize;
        let lines = crate::core::px(2, dpi) as usize;
        let bottom = self.size.cy.saturating_sub(crate::core::px(1, dpi));
        if bottom < lines as i32 || width <= inset * 2 {
            return;
        }
        let count = width * lines;
        let pixels = unsafe {
            slice::from_raw_parts_mut(
                self.bits
                    .cast::<u32>()
                    .add((bottom as usize - lines) * width),
                count,
            )
        };
        if saved.len() == count {
            pixels.copy_from_slice(saved);
        } else {
            saved.clear();
            saved.extend_from_slice(pixels);
        }
        for row in pixels.chunks_exact_mut(width) {
            row[inset..inset + (length.max(0) as usize).min(width - inset * 2)]
                .fill(0xff00_0000 | color);
        }
    }

    pub fn export(&self, path: &Path) -> std::io::Result<()> {
        let mut file = File::create(path)?;
        let len = (self.size.cx * self.size.cy * 4) as usize;
        file.write_all(&self.size.cx.to_le_bytes())?;
        file.write_all(&self.size.cy.to_le_bytes())?;
        unsafe { file.write_all(slice::from_raw_parts(self.bits, len)) }
    }

    pub fn capture(window: HWND) -> Result<Self> {
        unsafe {
            let mut area = RECT::default();
            GetWindowRect(window, &mut area)?;
            let bitmap = Self::new(area.right - area.left, area.bottom - area.top)?;
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(window);
            let printed = PrintWindow(window, bitmap.dc, PRINT_FULL_CONTENT);
            let _ = ShowWindow(window, SW_HIDE);
            if !printed.as_bool() {
                return Err(windows::core::Error::from_win32());
            }
            let len = (bitmap.size.cx * bitmap.size.cy * 4) as usize;
            for pixel in slice::from_raw_parts_mut(bitmap.bits, len).chunks_exact_mut(4) {
                pixel[3] = 255;
            }
            Ok(bitmap)
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

pub fn tray_badge(base: HICON, number: usize, color: u32) -> Result<HICON> {
    const SIDE: i32 = 32;
    const DIGITS: [[u8; 5]; 8] = [
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 2, 2, 2],
        [7, 5, 7, 5, 7],
    ];
    let bitmap = Bitmap::new(SIDE, SIDE)?;
    unsafe {
        DrawIconEx(bitmap.dc, 0, 0, base, SIDE, SIDE, 0, None, DI_NORMAL)?;
        let _ = GdiFlush();
        let pixels = slice::from_raw_parts_mut(bitmap.bits.cast::<u32>(), (SIDE * SIDE) as usize);
        let center: i32 = 24;
        for y in center - 7..=center + 7 {
            for x in center - 7..=center + 7 {
                if (x - center).pow(2) + (y - center).pow(2) <= 49 {
                    pixels[(y * SIDE + x) as usize] = 0xff00_0000 | color;
                }
            }
        }
        if let Some(rows) = number.checked_sub(1).and_then(|index| DIGITS.get(index)) {
            for (row, mask) in rows.iter().enumerate() {
                for col in 0..3 {
                    if mask & (1 << (2 - col)) != 0 {
                        for sub in [0, 1, SIDE as usize, SIDE as usize + 1] {
                            let start = (19 + 2 * row) * SIDE as usize + 21 + 2 * col;
                            pixels[start + sub] = 0xffff_ffff;
                        }
                    }
                }
            }
        }
        let mask_bits = [0u8; (SIDE * SIDE / 8) as usize];
        let mask = CreateBitmap(SIDE, SIDE, 1, 1, Some(mask_bits.as_ptr().cast()));
        if mask.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }
        SelectObject(bitmap.dc, bitmap.old);
        let result = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: bitmap.bitmap,
            ..Default::default()
        });
        let _ = DeleteObject(mask);
        result
    }
}

pub struct Canvas {
    target: ID2D1DCRenderTarget,
    resources: Rc<RenderResources>,
}

// D2D targets are canvas-specific. Only the factories and immutable formats
// are shared, on the thread owning the single-threaded D2D factory.
struct RenderResources {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    formats: [OnceCell<IDWriteTextFormat>; 3],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CardStyle {
    single: bool,
    opacity: i32,
    light: bool,
    hidden_body: Option<&'static str>,
    pinned: bool,
    expanded: bool,
    edge: Option<(usize, bool)>,
    group: Option<(u16, design::Language)>,
}

const TEXT_LEFT: f32 = 47.0;
const SENDER_GAP: f32 = 8.0;
const SENDER_SHARE: f32 = 0.4;

impl CardStyle {
    pub fn new(config: Config, light: bool) -> Self {
        Self {
            single: config.single,
            opacity: config.opacity,
            light,
            hidden_body: None,
            pinned: false,
            expanded: false,
            edge: None,
            group: None,
        }
    }

    pub fn with_state(mut self, hidden_body: Option<&'static str>, pinned: bool) -> Self {
        self.hidden_body = hidden_body;
        self.pinned = pinned;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    fn inline_sender(self) -> bool {
        self.single && !(self.expanded && self.group.is_some())
    }

    fn sender(self, notice: &Notice) -> &str {
        if self.hidden_body.is_some() || notice.title.trim().is_empty() {
            &notice.app
        } else {
            &notice.title
        }
    }

    pub fn edge(mut self, depth: usize, up: bool) -> Self {
        self.edge = Some((depth, up));
        self
    }

    pub fn with_group(mut self, count: u16, language: design::Language) -> Self {
        self.group = (count > 1).then_some((count, language));
        self
    }
}

impl RenderResources {
    fn acquire() -> Result<Rc<Self>> {
        thread_local! {
            static SHARED: RefCell<Weak<RenderResources>> = const { RefCell::new(Weak::new()) };
        }
        if let Some(existing) = SHARED.with_borrow(Weak::upgrade) {
            return Ok(existing);
        }
        let resources = Rc::new(Self {
            factory: unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? },
            write: unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? },
            formats: Default::default(),
        });
        // A weak reference cannot keep app-owned caches alive between bursts.
        SHARED.with_borrow_mut(|slot| *slot = Rc::downgrade(&resources));
        Ok(resources)
    }
}

impl Canvas {
    pub fn new() -> Result<Self> {
        unsafe {
            let resources = RenderResources::acquire()?;
            let target =
                resources
                    .factory
                    .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        ..Default::default()
                    })?;
            Ok(Self { target, resources })
        }
    }

    pub fn paint(
        &self,
        place: Placement,
        dpi: u32,
        style: CardStyle,
        notice: &Notice,
    ) -> Result<Bitmap> {
        let bitmap = Bitmap::new(place.width, place.height)?;
        self.paint_into(&bitmap, place, dpi, style, notice)?;
        Ok(bitmap)
    }

    pub fn paint_into(
        &self,
        bitmap: &Bitmap,
        place: Placement,
        dpi: u32,
        style: CardStyle,
        notice: &Notice,
    ) -> Result<()> {
        self.paint_body(bitmap, place, dpi, style, notice, &notice.body)
    }

    pub(super) fn paint_body(
        &self,
        bitmap: &Bitmap,
        place: Placement,
        dpi: u32,
        style: CardStyle,
        notice: &Notice,
        body: &str,
    ) -> Result<()> {
        let bounds = RECT {
            left: 0,
            top: 0,
            right: place.width,
            bottom: place.height,
        };
        let scale = dpi as f32 / 96.0;
        let width = place.width as f32 / scale;
        let height = place.height as f32 / scale;
        let palette = design::palette(style.light);
        let shadow = (style.opacity < 80).then_some(palette.card_shadow);
        let radius = design::DOUBLE_RADIUS - style.edge.map_or(0.0, |(depth, _)| depth as f32);
        let one_pixel = 1.0 / scale;
        let stroke = if style.pinned { 1.5 } else { one_pixel };
        let border = stroke / 2.0;
        let (top, bottom) = match style.edge {
            Some((_, true)) => (0.0, height + radius),
            Some((_, false)) => (-radius, height),
            None => (0.0, height),
        };
        let card = rounded(
            border,
            top + border,
            width - border,
            bottom - border,
            radius - border,
        );
        let icon_y = (height - 24.0) / 2.0;
        let icon = notice.icon.pixels();

        unsafe {
            self.target.BindDC(bitmap.dc, &bounds)?;
            self.target.SetDpi(dpi as f32, dpi as f32);
            self.target
                .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = self.target.CreateSolidColorBrush(
                &color(palette.card_fill, style.opacity as f32 / 100.0),
                None,
            )?;
            self.target.BeginDraw();
            self.target.Clear(Some(&color(0, 0.0)));
            self.target.FillRoundedRectangle(&card, &brush);
            let border_color = if style.pinned {
                palette.blue
            } else {
                palette.card_border
            };
            brush.SetColor(&color(border_color, 1.0));
            self.target
                .DrawRoundedRectangle(&card, &brush, stroke, None);

            let paint_contents = || -> Result<()> {
                if style.edge.is_some() {
                    return Ok(());
                }
                if let Some(icon) = icon {
                    let scale = 24.0 / icon.width.max(icon.height) as f32;
                    let half_width = icon.width as f32 * scale / 2.0;
                    let half_height = icon.height as f32 * scale / 2.0;
                    let icon_rect = rect(
                        25.0 - half_width,
                        icon_y + 12.0 - half_height,
                        25.0 + half_width,
                        icon_y + 12.0 + half_height,
                    );
                    let image = self.target.CreateBitmap(
                        D2D_SIZE_U {
                            width: icon.width,
                            height: icon.height,
                        },
                        Some(icon.pixels.as_ptr().cast()),
                        icon.width * 4,
                        &D2D1_BITMAP_PROPERTIES {
                            pixelFormat: D2D1_PIXEL_FORMAT {
                                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                            },
                            dpiX: 96.0,
                            dpiY: 96.0,
                        },
                    )?;
                    self.target.DrawBitmap(
                        &image,
                        Some(&icon_rect),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                } else {
                    brush.SetColor(&color(notice.accent, 1.0));
                    self.target.FillRoundedRectangle(
                        &rounded(13.0, icon_y, 37.0, icon_y + 24.0, 6.0),
                        &brush,
                    );
                    brush.SetColor(&color(0xf9fbff, 1.0));
                    self.target.FillRoundedRectangle(
                        &rounded(18.0, icon_y + 7.0, 32.0, icon_y + 10.0, 1.5),
                        &brush,
                    );
                    self.target.FillRoundedRectangle(
                        &rounded(18.0, icon_y + 14.0, 29.0, icon_y + 17.0, 1.5),
                        &brush,
                    );
                }

                let body = style.hidden_body.map_or(body, |hidden| hidden);
                let end = width
                    - if style.pinned || style.expanded {
                        28.0
                    } else {
                        13.0
                    };
                let inline = style.inline_sender();
                let prefix;
                let body = if let Some((count, _)) = style.group.filter(|_| inline) {
                    prefix = format!("{count} · {body}");
                    &prefix
                } else {
                    body
                };
                let mut left = TEXT_LEFT;
                let top = if inline {
                    brush.SetColor(&color(palette.card_title, 1.0));
                    let sender_width = self.text(
                        style.sender(notice),
                        design::SINGLE_TITLE_FONT,
                        rect(left, 0.0, left + (end - left) * SENDER_SHARE, height),
                        &brush,
                        shadow,
                        false,
                    )?;
                    left += sender_offset(sender_width);
                    0.0
                } else {
                    let header = if let Some((count, language)) = style.group {
                        format!(
                            "{} · {}",
                            if style.single {
                                style.sender(notice)
                            } else {
                                &notice.app
                            },
                            design::group_summary(count, language)
                        )
                    } else if style.hidden_body.is_some() || notice.title.is_empty() {
                        notice.app.clone()
                    } else {
                        format!("{} · {}", notice.app, notice.title)
                    };
                    brush.SetColor(&color(palette.card_title, 1.0));
                    self.text(
                        &header,
                        design::DOUBLE_TITLE_FONT,
                        rect(47.0, 7.0, end, 24.0),
                        &brush,
                        shadow,
                        false,
                    )?;
                    24.0
                };
                brush.SetColor(&color(palette.card_body, 1.0));
                self.text(
                    body,
                    if inline {
                        design::SINGLE_BODY_FONT
                    } else {
                        design::DOUBLE_BODY_FONT
                    },
                    rect(left, top, end, if inline { height } else { height - 6.0 }),
                    &brush,
                    shadow,
                    style.expanded,
                )?;
                if style.pinned {
                    let inset = CLOSE_INSET as f32;
                    let size = CLOSE_SIZE as f32;
                    let close = rounded(
                        width - inset - size,
                        inset,
                        width - inset,
                        inset + size,
                        size / 2.0,
                    );
                    brush.SetColor(&color(palette.field, 1.0));
                    self.target.FillRoundedRectangle(&close, &brush);
                    brush.SetColor(&color(palette.tab_text, 1.0));
                    let point = |dx, dy| D2D_POINT_2F {
                        x: width - inset - size / 2.0 + dx,
                        y: inset + size / 2.0 + dy,
                    };
                    self.target
                        .DrawLine(point(-3.0, -3.0), point(3.0, 3.0), &brush, 1.2, None);
                    self.target
                        .DrawLine(point(3.0, -3.0), point(-3.0, 3.0), &brush, 1.2, None);
                }
                Ok(())
            };
            let painted = paint_contents();
            let ended = self.target.EndDraw(None, None);
            painted?;
            ended?;
        }
        Ok(())
    }

    unsafe fn format(&self, size: f32, wrap: bool) -> Result<&IDWriteTextFormat> {
        let slot = &self.resources.formats[if wrap {
            2
        } else {
            usize::from(size == design::DOUBLE_BODY_FONT)
        }];
        if let Some(format) = slot.get() {
            return Ok(format);
        }
        let style = self.resources.write.CreateTextFormat(
            design::UI_TEXT_FACE,
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("zh-CN"),
        )?;
        style.SetWordWrapping(if wrap {
            DWRITE_WORD_WRAPPING_EMERGENCY_BREAK
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        })?;
        if wrap {
            style.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, 18.0, 14.0)?;
        }
        style.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let sign = self.resources.write.CreateEllipsisTrimmingSign(&style)?;
        style.SetTrimming(
            &DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                ..Default::default()
            },
            &sign,
        )?;
        let _ = slot.set(style);
        Ok(slot.get().unwrap())
    }

    pub(super) fn height(
        &self,
        style: CardStyle,
        notice: &Notice,
        body: &str,
        width: i32,
        dpi: u32,
    ) -> i32 {
        let inline = style.inline_sender();
        let base = if inline {
            design::SINGLE_HEIGHT
        } else {
            design::DOUBLE_HEIGHT
        };
        let lines = if style.expanded && style.hidden_body.is_none() {
            let mut available = width as f32 * 96.0 / dpi as f32 - TEXT_LEFT - 28.0;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            unsafe {
                // Use the same trimmed sender width as paint, including the gap.
                if inline {
                    let cap = available * SENDER_SHARE;
                    let mut sender = DWRITE_TEXT_METRICS::default();
                    if self
                        .text_layout(
                            style.sender(notice),
                            design::SINGLE_TITLE_FONT,
                            cap,
                            base as f32,
                            false,
                        )
                        .and_then(|layout| layout.GetMetrics(&mut sender))
                        .is_ok()
                    {
                        available -= sender_offset(sender.width.min(cap));
                    }
                }
                let size = if inline {
                    design::SINGLE_BODY_FONT
                } else {
                    design::DOUBLE_BODY_FONT
                };
                let _ = self
                    .text_layout(body, size, available.max(1.0), 1000.0, true)
                    .and_then(|layout| layout.GetMetrics(&mut metrics));
            }
            metrics.lineCount.clamp(1, 3) as i32
        } else {
            1
        };
        crate::core::px(base + 18 * (lines - 1), dpi)
    }

    unsafe fn text_layout(
        &self,
        text: &str,
        font_size: f32,
        width: f32,
        height: f32,
        wrap: bool,
    ) -> Result<IDWriteTextLayout> {
        let style = self.format(font_size, wrap)?;
        let mut utf16 = [0u16; 1100];
        let mut length = 0;
        for character in text.chars() {
            if length + character.len_utf16() > utf16.len() {
                break;
            }
            length += character.encode_utf16(&mut utf16[length..]).len();
        }
        self.resources
            .write
            .CreateTextLayout(&utf16[..length], style, width, height)
    }

    unsafe fn text(
        &self,
        text: &str,
        font_size: f32,
        area: D2D_RECT_F,
        brush: &ID2D1SolidColorBrush,
        shadow: Option<u32>,
        wrap: bool,
    ) -> Result<f32> {
        if area.right <= area.left || text.is_empty() {
            return Ok(0.0);
        }
        let width = area.right - area.left;
        let layout = self.text_layout(text, font_size, width, area.bottom - area.top, wrap)?;
        if let Some(shadow) = shadow {
            let fill = brush.GetColor();
            brush.SetColor(&color(shadow, 0.95));
            self.target.DrawTextLayout(
                D2D_POINT_2F {
                    x: area.left + 0.7,
                    y: area.top + 1.0,
                },
                &layout,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
            brush.SetColor(&fill);
        }
        self.target.DrawTextLayout(
            D2D_POINT_2F {
                x: area.left,
                y: area.top,
            },
            &layout,
            brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        Ok(metrics.width.min(width))
    }
}

fn sender_offset(width: f32) -> f32 {
    if width > 0.0 {
        width + SENDER_GAP
    } else {
        0.0
    }
}

fn color(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 255) as f32 / 255.0,
        g: ((rgb >> 8) & 255) as f32 / 255.0,
        b: (rgb & 255) as f32 / 255.0,
        a: alpha,
    }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn rounded(left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(left, top, right, bottom),
        radiusX: radius,
        radiusY: radius,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_card_bitmap_repaints_in_both_themes() -> Result<()> {
        let config = Config {
            opacity: 100,
            ..Config::default()
        };
        let place = Placement {
            x: 0,
            y: 0,
            width: config.width,
            height: config.height(),
        };
        let sample = Notice::sample(0, design::Language::Chinese);
        let canvas = Canvas::new()?;
        let bitmap = Bitmap::new(place.width, place.height)?;
        // Above the text and inside the card, the pixel is only background.
        let offset = ((place.width * 3 + place.width / 2) * 4) as usize;
        for light in [false, true, false] {
            canvas.paint_into(&bitmap, place, 96, CardStyle::new(config, light), &sample)?;
            let fill = design::palette(light).card_fill | 0xff00_0000;
            let pixel = unsafe { bitmap.bits.add(offset).cast::<u32>().read_unaligned() };
            assert_eq!(pixel, fill);
        }
        Ok(())
    }
}
