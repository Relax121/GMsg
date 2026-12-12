//! Small, reusable drawing surfaces for Win32 controls. All coordinates passed
//! to coverage functions are in physical pixels, including fractional DPI.
use super::*;

thread_local! {
    static MASK: RefCell<Option<render::Bitmap>> = const { RefCell::new(None) };
}

pub(in crate::native) fn release() {
    MASK.with(|cache| {
        if let Ok(mut bitmap) = cache.try_borrow_mut() {
            bitmap.take();
        }
    });
}

fn surface(cache: &mut Option<render::Bitmap>, w: i32, h: i32) -> Option<&mut render::Bitmap> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let (_, size) = cache.as_ref().map(|b| b.surface()).unwrap_or_default();
    if size.cx < w || size.cy < h {
        cache.take();
        *cache = Some(render::Bitmap::new(w.max(size.cx), h.max(size.cy)).ok()?);
    }
    cache.as_mut()
}

pub(super) fn distance(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

// Integrate only boundary pixels. Interior and exterior pixels take one sample.
pub(super) fn coverage(x: f32, y: f32, sdf: impl Fn(f32, f32) -> f32) -> f32 {
    let d = sdf(x, y);
    if d.abs() > 0.71 {
        return if d < 0.0 { 1.0 } else { 0.0 };
    }
    let mut sum = 0.0;
    for dy in [-0.375, -0.125, 0.125, 0.375] {
        for dx in [-0.375, -0.125, 0.125, 0.375] {
            sum += (0.5 - 4.0 * sdf(x + dx, y + dy)).clamp(0.0, 1.0);
        }
    }
    sum / 16.0
}

fn premultiplied(ink: u32, alpha: f32) -> u32 {
    let a = (255.0 * alpha.clamp(0.0, 1.0)).round() as u32;
    let channel = |shift: u32| ((((ink >> shift) & 255) * a + 127) / 255) << shift;
    (a << 24) | channel(16) | channel(8) | channel(0)
}

unsafe fn composite(dst: HDC, src: HDC, area: RECT, x: i32, y: i32) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let _ = AlphaBlend(
        dst,
        area.left,
        area.top,
        w,
        h,
        src,
        x,
        y,
        w,
        h,
        BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        },
    );
}

// Upload just the four corners. The long straight spans stay GDI fills even
// for a full settings group at high DPI. The same mask also draws focus rings.
pub(super) unsafe fn rounded(dc: HDC, bounds: RECT, diameter: i32, stroke: i32, ink: u32) -> bool {
    let RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    } = bounds;
    let diameter = diameter.min(r - l).min(b - t);
    if diameter < 2 || !RectVisible(dc, &bounds).as_bool() {
        return diameter >= 2;
    }
    let half = diameter / 2;
    let radius = diameter as f32 / 2.0;
    let side = half * 2;
    MASK.with(|cache| {
        let Ok(mut cache) = cache.try_borrow_mut() else {
            return false;
        };
        let Some(bitmap) = surface(&mut cache, side, side) else {
            return false;
        };
        let (src, size) = bitmap.surface();
        let stride = size.cx as usize;
        let pixels = bitmap.pixels_mut();
        for y in 0..half {
            for x in 0..half {
                let amount = coverage(x as f32 + 0.5 - radius, y as f32 + 0.5 - radius, |u, v| {
                    let d = distance(u, v) - radius;
                    if stroke == 0 {
                        d
                    } else {
                        d.max(-d - stroke as f32)
                    }
                });
                let pixel = premultiplied(ink, amount);
                for row in [y, side - y - 1] {
                    let offset = row as usize * stride;
                    pixels[offset + x as usize] = pixel;
                    pixels[offset + (side - x - 1) as usize] = pixel;
                }
            }
        }
        let span = |a, c, d, e| {
            if a < d && c < e {
                fill(dc, rect(a, c, d, e), 0, ink);
            }
        };
        if stroke == 0 {
            span(l + half, t, r - half, b);
            span(l, t + half, l + half, b - half);
            span(r - half, t + half, r, b - half);
        } else {
            span(l + half, t, r - half, t + stroke);
            span(l + half, b - stroke, r - half, b);
            span(l, t + half, l + stroke, b - half);
            span(r - stroke, t + half, r, b - half);
        }
        for (x, sx) in [(l, 0), (r - half, half)] {
            for (y, sy) in [(t, 0), (b - half, half)] {
                composite(dc, src, rect(x, y, x + half, y + half), sx, sy);
            }
        }
        true
    })
}
