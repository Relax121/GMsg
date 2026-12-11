use std::{fs::File, io::Write, path::Path, ptr, slice};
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
    fn new(width: i32, height: i32) -> Result<Self> {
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
    write: IDWriteFactory,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CardStyle {
    single: bool,
    opacity: i32,
    light: bool,
    hidden_body: Option<&'static str>,
    pinned: bool,
    group: Option<(u16, design::Language)>,
}

impl CardStyle {
    pub fn new(config: Config, light: bool) -> Self {
        Self {
            single: config.single,
            opacity: config.opacity,
            light,
            hidden_body: None,
            pinned: false,
            group: None,
        }
    }

    pub fn with_state(mut self, hidden_body: Option<&'static str>, pinned: bool) -> Self {
        self.hidden_body = hidden_body;
        self.pinned = pinned;
        self
    }

    pub fn with_group(mut self, count: u16, language: design::Language) -> Self {
        self.group = (count > 1).then_some((count, language));
        self
    }
}

impl Canvas {
    pub fn new() -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                ..Default::default()
            })?;
            let write = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            Ok(Self { target, write })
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
        let radius = if style.single {
            height / 2.0
        } else {
            design::DOUBLE_RADIUS
        };
        let one_pixel = 1.0 / scale;
        let stroke = if style.pinned { 1.5 } else { one_pixel };
        let border = stroke / 2.0;
        let card = rounded(
            border,
            border,
            width - border,
            height - border,
            radius - border,
        );
        let icon_y = if style.single {
            (height - 16.0) / 2.0
        } else {
            7.0
        };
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
                if let Some(icon) = icon {
                    let scale = 16.0 / icon.width.max(icon.height) as f32;
                    let half_width = icon.width as f32 * scale / 2.0;
                    let half_height = icon.height as f32 * scale / 2.0;
                    let icon_rect = rect(
                        18.0 - half_width,
                        icon_y + 8.0 - half_height,
                        18.0 + half_width,
                        icon_y + 8.0 + half_height,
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
                        &rounded(10.0, icon_y, 26.0, icon_y + 16.0, 4.0),
                        &brush,
                    );
                    brush.SetColor(&color(0xf9fbff, 1.0));
                    self.target.FillRoundedRectangle(
                        &rounded(13.5, icon_y + 4.5, 22.5, icon_y + 7.0, 1.2),
                        &brush,
                    );
                    self.target.FillRoundedRectangle(
                        &rounded(13.5, icon_y + 9.0, 20.5, icon_y + 11.4, 1.2),
                        &brush,
                    );
                }

                let summary = style
                    .group
                    .map(|(count, language)| design::group_summary(count, language));
                let body = style
                    .hidden_body
                    .or(summary.as_deref())
                    .unwrap_or(&notice.body);
                let use_app_title = style.hidden_body.is_some() || summary.is_some();
                let content_end = width - if style.pinned { 26.0 } else { 10.0 };
                if style.single {
                    brush.SetColor(&color(palette.card_title, 1.0));
                    let label = if use_app_title
                        || notice.title.is_empty()
                        || (notice.id.is_some() && icon.is_none())
                    {
                        &notice.app
                    } else {
                        &notice.title
                    };
                    let used = self.text(
                        label,
                        design::SINGLE_TITLE_FONT,
                        rect(34.0, 0.0, (width * 0.52).max(35.0), height),
                        &brush,
                        shadow,
                    )?;
                    brush.SetColor(&color(palette.card_body, 1.0));
                    self.text(
                        body,
                        design::SINGLE_BODY_FONT,
                        rect(used + 43.0, 0.0, content_end, height),
                        &brush,
                        shadow,
                    )?;
                } else {
                    brush.SetColor(&color(palette.card_title, 1.0));
                    let header = if use_app_title || notice.title.is_empty() {
                        notice.app.clone()
                    } else {
                        format!("{}  ·  {}", notice.app, notice.title)
                    };
                    self.text(
                        &header,
                        design::DOUBLE_TITLE_FONT,
                        rect(33.0, 5.0, content_end, 24.0),
                        &brush,
                        shadow,
                    )?;
                    brush.SetColor(&color(palette.card_body, 1.0));
                    self.text(
                        body,
                        design::DOUBLE_BODY_FONT,
                        rect(10.0, 24.0, width - 10.0, height - 4.0),
                        &brush,
                        shadow,
                    )?;
                }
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

    unsafe fn text(
        &self,
        text: &str,
        font_size: f32,
        area: D2D_RECT_F,
        brush: &ID2D1SolidColorBrush,
        shadow: Option<u32>,
    ) -> Result<f32> {
        if area.right <= area.left || text.is_empty() {
            return Ok(0.0);
        }
        let style = self.write.CreateTextFormat(
            design::UI_TEXT_FACE,
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            font_size,
            w!("zh-CN"),
        )?;
        style.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        style.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let sign = self.write.CreateEllipsisTrimmingSign(&style)?;
        style.SetTrimming(
            &DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                ..Default::default()
            },
            &sign,
        )?;
        let mut utf16 = [0u16; 512];
        let mut length = 0;
        for character in text.chars() {
            if length + character.len_utf16() > utf16.len() {
                break;
            }
            length += character.encode_utf16(&mut utf16[length..]).len();
        }
        let width = area.right - area.left;
        let layout =
            self.write
                .CreateTextLayout(&utf16[..length], &style, width, area.bottom - area.top)?;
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
