//! A single opaque Direct2D submission for a dirty rectangle. The caller owns
//! layout, input and animation. No window state is retained by the renderer.
use super::*;

pub(in crate::native) type Image = ID2D1Bitmap;

pub(in crate::native) struct Surface {
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    formats: Vec<IDWriteTextFormat>,
    resources: Rc<RenderResources>,
}

#[derive(Clone, Copy)]
pub(in crate::native) struct Frame<'a> {
    surface: &'a Surface,
    x: f32,
    y: f32,
}

impl Surface {
    pub(in crate::native) unsafe fn new(
        fonts: &[(PCWSTR, f32, bool)],
        software: bool,
    ) -> Result<Self> {
        let resources = RenderResources::acquire()?;
        let target = resources
            .factory
            .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: if software {
                    D2D1_RENDER_TARGET_TYPE_SOFTWARE
                } else {
                    D2D1_RENDER_TARGET_TYPE_DEFAULT
                },
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
        let brush = target.CreateSolidColorBrush(&color(0, 1.0), None)?;
        let mut formats = Vec::with_capacity(fonts.len());
        for &(face, height, bold) in fonts {
            let format = resources.write.CreateTextFormat(
                face,
                None,
                if bold {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                height,
                w!("zh-CN"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let sign = resources.write.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &sign,
            )?;
            formats.push(format);
        }
        Ok(Self {
            target,
            brush,
            formats,
            resources,
        })
    }

    pub(in crate::native) unsafe fn draw(
        &self,
        dc: HDC,
        dirty: RECT,
        paint: impl FnOnce(Frame<'_>),
    ) -> Result<()> {
        self.target.BindDC(dc, &dirty)?;
        self.target.BeginDraw();
        paint(Frame {
            surface: self,
            x: -dirty.left as f32,
            y: -dirty.top as f32,
        });
        self.target.EndDraw(None, None)
    }
}

impl<'a> Frame<'a> {
    pub(in crate::native) fn at(self, area: RECT) -> Self {
        Self {
            x: self.x + area.left as f32,
            y: self.y + area.top as f32,
            ..self
        }
    }

    fn bounds(self, r: RECT) -> D2D_RECT_F {
        rect(
            self.x + r.left as f32,
            self.y + r.top as f32,
            self.x + r.right as f32,
            self.y + r.bottom as f32,
        )
    }

    unsafe fn ink(self, rgb: u32, alpha: f32) -> &'a ID2D1SolidColorBrush {
        self.surface.brush.SetColor(&color(rgb, alpha));
        &self.surface.brush
    }

    pub(in crate::native) unsafe fn fill(self, area: RECT, diameter: i32, rgb: u32) {
        self.interpolate(area, area, 0.0, diameter as f32 / 2.0, rgb);
    }

    pub(in crate::native) unsafe fn interpolate(
        self,
        area: RECT,
        end: RECT,
        t: f32,
        radius: f32,
        rgb: u32,
    ) {
        let mut r = self.bounds(area);
        r.left += (end.left - area.left) as f32 * t;
        r.right += (end.right - area.right) as f32 * t;
        r.top += (end.top - area.top) as f32 * t;
        r.bottom += (end.bottom - area.bottom) as f32 * t;
        let brush = self.ink(rgb, 1.0);
        if radius <= 0.0 {
            self.surface.target.FillRectangle(&r, brush);
        } else {
            self.surface.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: r,
                    radiusX: radius,
                    radiusY: radius,
                },
                brush,
            );
        }
    }

    pub(in crate::native) unsafe fn dot(self, x: f32, y: f32, radius: f32, rgb: u32, alpha: f32) {
        self.surface.target.FillEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: self.x + x,
                    y: self.y + y,
                },
                radiusX: radius,
                radiusY: radius,
            },
            self.ink(rgb, alpha),
        );
    }

    pub(in crate::native) unsafe fn line(self, a: (f32, f32), b: (f32, f32), width: f32, rgb: u32) {
        let point = |(x, y)| D2D_POINT_2F {
            x: self.x + x,
            y: self.y + y,
        };
        self.surface
            .target
            .DrawLine(point(a), point(b), self.ink(rgb, 1.0), width, None);
        for (x, y) in [a, b] {
            self.dot(x, y, width * 0.5, rgb, 1.0);
        }
    }

    pub(in crate::native) unsafe fn text(
        self,
        idx: usize,
        value: &str,
        area: RECT,
        rgb: u32,
        align: DRAW_TEXT_FORMAT,
    ) {
        if value.is_empty() || area.right <= area.left || area.bottom <= area.top {
            return;
        }
        let font = &self.surface.formats[idx];
        let alignment = if align.contains(DT_CENTER) {
            DWRITE_TEXT_ALIGNMENT_CENTER
        } else if align.contains(DT_RIGHT) {
            DWRITE_TEXT_ALIGNMENT_TRAILING
        } else {
            DWRITE_TEXT_ALIGNMENT_LEADING
        };
        if font.GetTextAlignment() != alignment {
            let _ = font.SetTextAlignment(alignment);
        }
        let mut buf = [0u16; 256];
        let n = value
            .encode_utf16()
            .zip(buf.iter_mut())
            .map(|(c, d)| *d = c)
            .count();
        self.surface.target.DrawText(
            &buf[..n],
            font,
            &self.bounds(area),
            self.ink(rgb, 1.0),
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }

    pub(in crate::native) unsafe fn upload(self, bitmap: &Bitmap, opaque: bool) -> Result<Image> {
        let size = bitmap.size;
        let _ = GdiFlush();
        self.surface.target.CreateBitmap(
            D2D_SIZE_U {
                width: size.cx as u32,
                height: size.cy as u32,
            },
            Some(bitmap.bits.cast()),
            size.cx as u32 * 4,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: if opaque {
                        D2D1_ALPHA_MODE_IGNORE
                    } else {
                        D2D1_ALPHA_MODE_PREMULTIPLIED
                    },
                },
                dpiX: 96.0,
                dpiY: 96.0,
            },
        )
    }

    pub(in crate::native) unsafe fn image(self, image: &Image, area: RECT, alpha: f32) {
        self.surface.target.DrawBitmap(
            image,
            Some(&self.bounds(area)),
            alpha,
            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            None,
        );
    }

    pub(in crate::native) unsafe fn backdrop(self, image: &Image, area: RECT, radius: f32) {
        let r = self.bounds(area);
        let target = &self.surface.target;
        let Ok(brush) = target.CreateBitmapBrush(image, None, None) else {
            return;
        };
        brush.SetTransform(&windows::Foundation::Numerics::Matrix3x2 {
            M11: 1.0,
            M22: 1.0,
            M31: r.left,
            M32: r.bottom - image.GetSize().height,
            ..Default::default()
        });
        target.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: radius,
                radiusY: radius,
            },
            &brush,
        );
    }

    pub(in crate::native) unsafe fn tile(self, x: f32, y: f32, side: f32, width: f32, rgb: u32) {
        let d = side * 0.5;
        let (x, y) = (self.x + x, self.y + y);
        self.surface.target.DrawRoundedRectangle(
            &rounded(x - d, y - d, x + d, y + d, side * 0.24),
            self.ink(rgb, 1.0),
            width,
            None,
        );
    }

    pub(in crate::native) unsafe fn half_disc(self, x: f32, y: f32, r: f32, angle: f32, rgb: u32) {
        let Ok(path) = self.surface.resources.factory.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = path.Open() else { return };
        let point = |a: f32| D2D_POINT_2F {
            x: self.x + x + r * a.cos(),
            y: self.y + y + r * a.sin(),
        };
        let start = angle - std::f32::consts::FRAC_PI_2;
        sink.BeginFigure(point(start), D2D1_FIGURE_BEGIN_FILLED);
        for i in 1..=24 {
            sink.AddLine(point(start + i as f32 * std::f32::consts::PI / 24.0));
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        if sink.Close().is_ok() {
            self.surface
                .target
                .FillGeometry(&path, self.ink(rgb, 1.0), None);
        }
    }

    pub(in crate::native) unsafe fn ring(self, x: f32, y: f32, r: f32, width: f32, rgb: u32) {
        self.surface.target.DrawEllipse(
            &D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: self.x + x,
                    y: self.y + y,
                },
                radiusX: r,
                radiusY: r,
            },
            self.ink(rgb, 1.0),
            width,
            None,
        );
    }

    pub(in crate::native) unsafe fn clip(self, area: RECT, draw: impl FnOnce()) {
        self.surface
            .target
            .PushAxisAlignedClip(&self.bounds(area), D2D1_ANTIALIAS_MODE_ALIASED);
        draw();
        self.surface.target.PopAxisAlignedClip();
    }
}
