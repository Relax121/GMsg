use super::*;
use crate::core::{stack, Rect, LIMIT};

#[derive(PartialEq, Eq, Clone, Copy)]
struct Key {
    dpi: u32,
    width: i32,
    opacity: i32,
    single: bool,
    count: usize,
    hidden: bool,
    light: bool,
    language: Language,
    expanded: bool,
}

pub(super) struct Cache {
    canvas: render::Canvas,
    background: Option<(u32, bool, render::frame::Image)>,
    layers: Vec<(Placement, render::frame::Image)>,
    key: Option<Key>,
}

impl Cache {
    fn new() -> windows::core::Result<Self> {
        Ok(Self {
            canvas: render::Canvas::new()?,
            background: None,
            layers: Vec::new(),
            key: None,
        })
    }

    unsafe fn prepare(
        &mut self,
        f: Frame,
        key: Key,
        style: render::CardStyle,
    ) -> windows::core::Result<()> {
        if self.key == Some(key) {
            return Ok(());
        }
        self.key = None;
        self.layers.clear();
        if !matches!(self.background,Some((dpi,light,_)) if dpi==key.dpi && light==key.light) {
            self.background = None;
            let mut background = render::Bitmap::new(px(466, key.dpi), px(118, key.dpi))?;
            background.preview_background(
                design::palette(key.light).list,
                if key.light { 0xdceeff } else { 0x203551 },
            );
            self.background = Some((key.dpi, key.light, f.upload(&background, true)?));
        }
        let mut offset = 0;
        for i in 0..key.count.min(LIMIT) {
            let demo = Notice::sample(i, key.language);
            let edge = !key.expanded && i != 0;
            let style = if edge {
                style.edge(i, false)
            } else {
                style.expanded(key.expanded)
            };
            let width = px(key.width - if edge { 16 * i as i32 } else { 0 }, key.dpi);
            let height = if edge {
                px(7, key.dpi)
            } else {
                self.canvas.height(style, &demo, &demo.body, width, key.dpi)
            };
            let place = Placement {
                x: 0,
                y: offset,
                width,
                height,
            };
            let bitmap = self.canvas.paint(place, key.dpi, style, &demo)?;
            self.layers.push((place, f.upload(&bitmap, false)?));
            offset += height + px(8, key.dpi);
        }
        self.key = Some(key);
        Ok(())
    }
}

impl Panel {
    fn preview_width(&self) -> i32 {
        self.config.get().width.min(446)
    }

    pub(super) fn preview_hit(&self) -> RECT {
        let width = self.preview_width();
        let height = self.config.get().height() + 7 * (self.card_options.get().limit as i32 - 1);
        self.area(
            405 - width / 2,
            88,
            width,
            height + self.preview_extra.get(),
        )
    }

    pub(super) unsafe fn invalidate_preview(&self, hwnd: HWND) {
        if self.page.get() != Page::Appearance {
            return;
        }
        if let Ok(surface) = control(hwnd, PREVIEW_SURFACE as i32) {
            scene::invalidate(surface);
        }
    }

    pub(super) unsafe fn layout_preview(&self, host: HWND) {
        let Ok(surface) = GetDlgItem(host, PREVIEW_SURFACE as i32) else {
            return;
        };
        let dpi = self.dpi.get();
        // Only move the floating preview. Controls keep their coordinates and focus.
        scene::invalidate(surface);
        let _ = SetWindowPos(
            surface,
            HWND_TOP,
            px(172, dpi) - px(design::SIDEBAR_WIDTH, dpi),
            px(54, dpi) - px(PAGE_TOP, dpi),
            px(466, dpi),
            px(118 + self.preview_extra.get(), dpi),
            SWP_NOACTIVATE | SWP_NOCOPYBITS,
        );
        scene::invalidate(surface);
    }

    pub(super) unsafe fn step_preview(&self, hwnd: HWND) {
        let _ = KillTimer(hwnd, STACK_TIMER);
        if self.page.get() != Page::Appearance {
            return;
        }
        let now = crate::native::tick();
        let open = self.hover.get().target == HoverTarget::Preview;
        let mut motion = self.preview_motion.get();
        let animate = crate::native::animations_enabled() && self.request_motion(hwnd);
        motion.set(now, open, animate);
        self.preview_motion.set(motion);
        self.preview_running.set(motion.moving(now));
        self.invalidate_preview(hwnd);
    }

    pub(super) unsafe fn paint_preview(&self, drawing: Item) {
        let dpi = self.dpi.get();
        let config = self.config.get();
        let options = self.card_options.get();
        let now = crate::native::tick();
        let motion = self.preview_motion.get();
        let expanded = motion.moving(now) || motion.fraction(now, 1) > 0.0;
        let key = Key {
            dpi,
            width: self.preview_width(),
            opacity: config.opacity,
            single: config.single,
            hidden: options.hide_body,
            count: options.limit,
            light: self.light.get(),
            language: self.language.get(),
            expanded,
        };
        let style = render::CardStyle::new(config, key.light)
            .with_state(key.hidden.then(|| self.label(design::HIDDEN_BODY)), false);
        let Ok(mut cache) = self.preview_cache.try_borrow_mut() else {
            return;
        };
        if cache.is_none() {
            *cache = Cache::new().ok();
        }
        let Some(cache) = cache.as_mut() else {
            return;
        };
        if cache.prepare(drawing.frame, key, style).is_err() {
            cache.layers.clear();
            cache.background = None;
            return;
        }
        let Some((first, _)) = cache.layers.first() else {
            return;
        };
        let mut front = *first;
        front.x = px(405, dpi) - front.width / 2;
        front.y = px(88, dpi);
        let mut extent = front.y + front.height;
        let mut frames = [(0, 0, 0u8); LIMIT];
        for (i, (place, _)) in cache.layers.iter().enumerate() {
            let amount = motion.fraction(now, i);
            let layer = stack::layer(
                front,
                place.height,
                i,
                place.y,
                false,
                amount,
                dpi,
                Rect {
                    left: 0,
                    top: 0,
                    right: px(660, dpi),
                    bottom: px(520, dpi),
                },
            );
            let (x, y, alpha) = if i == 0 {
                (front.x, front.y, 255)
            } else if !expanded {
                (
                    layer.x,
                    front.y + front.height + (i as i32 - 1) * px(7, dpi),
                    if i == 1 { 217 } else { 166 },
                )
            } else {
                (front.x, layer.y, (amount * 255.0) as u8)
            };
            frames[i] = (x, y, alpha);
            extent = extent.max(y + place.height);
        }
        let extra = ((extent - px(158, dpi)).max(0) * 96 + dpi as i32 - 1) / dpi as i32;
        if self.preview_extra.replace(extra) != extra {
            if let Ok(panel) = GetParent(drawing.hwnd).and_then(|host| GetParent(host)) {
                let _ = PostMessageW(panel, PREVIEW_LAYOUT, WPARAM(0), LPARAM(0));
            }
        }

        let f = drawing.frame;
        let bounds = drawing.bounds;
        if let Some((_, _, bg)) = &cache.background {
            f.backdrop(bg, bounds, 12.0 * dpi as f32 / 96.0);
        }
        let count = options.limit;
        let time = self.format_value(1, config.duration_tenths);
        let summary = if key.language == Language::Chinese {
            format!("{count} 条 · {time}")
        } else {
            format!(
                "{count} {} · {time}",
                if count == 1 { "alert" } else { "alerts" }
            )
        };

        f.text(
            7,
            self.label(Text("实时预览", "Live preview")),
            self.area(14, 4, 180, 24),
            self.colors().text,
            DT_LEFT,
        );
        f.text(
            5,
            &summary,
            self.area(198, 4, 252, 24),
            self.colors().muted,
            DT_RIGHT,
        );
        for (i, (place, image)) in cache.layers.iter().enumerate().rev() {
            let (x, y, alpha) = frames[i];
            let (x, y) = (x - px(172, dpi), y - px(54, dpi));
            f.image(
                image,
                rect(x, y, x + place.width, y + place.height),
                alpha as f32 / 255.0,
            );
        }
    }
}
