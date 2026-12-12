use super::*;

const BUTTONS: [u16; 9] = [
    TABS[0],
    TABS[1],
    TABS[2],
    MUTE,
    MINIMIZE,
    UPDATES,
    DEMO,
    RESET,
    SOURCE_OPEN,
];

#[derive(Clone, Copy, Default)]
struct Transition {
    start: u64,
    from: f32,
    to: f32,
    duration: u32,
}

impl Transition {
    fn value(self, now: u64, bounce: bool) -> f32 {
        let elapsed = now.saturating_sub(self.start);
        if elapsed >= self.duration as u64 {
            return self.to;
        }
        let fraction = elapsed as f32 / self.duration as f32;
        self.from + (self.to - self.from) * css_ease(fraction, bounce)
    }

    fn retarget(&mut self, now: u64, to: f32, duration: u32, bounce: bool) {
        if to != self.to || duration == 0 {
            *self = Self {
                start: now,
                from: self.value(now, bounce),
                to,
                duration,
            };
        }
    }

    fn tick(&mut self, now: u64) -> bool {
        if self.duration == 0 {
            return false;
        }
        if now.saturating_sub(self.start) >= self.duration as u64 {
            self.duration = 0;
        }
        true
    }
}

pub(super) fn css_ease(fraction: f32, bounce: bool) -> f32 {
    if bounce {
        bezier(fraction, [1.02, -0.12, 0.10], [4.68, -6.36, 2.68])
    } else {
        bezier(fraction, [0.75, -0.75, 1.0], [0.3, 2.4, -1.7])
    }
}

pub(super) fn selection_ease(fraction: f32) -> f32 {
    // cubic-bezier(.28, .46, .24, 1). Avoid spending half of the travel in two frames.
    bezier(fraction, [0.84, -0.96, 1.12], [1.38, 0.24, -0.62])
}

fn bezier(fraction: f32, x: [f32; 3], y: [f32; 3]) -> f32 {
    let sample = |t: f32, [a, b, c]: [f32; 3]| t * (a + t * (b + t * c));
    if fraction <= 0.0 || fraction >= 1.0 {
        return fraction.clamp(0.0, 1.0);
    }
    // Invert CSS time (x) before sampling y. The icon curve may overshoot 1.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..12 {
        let t = (low + high) * 0.5;
        if sample(t, x) < fraction {
            low = t;
        } else {
            high = t;
        }
    }
    let t = (low + high) * 0.5;
    sample(t, y)
}

#[derive(Default)]
pub(super) struct Navigation {
    hover: Cell<[Transition; BUTTONS.len()]>,
    icons: Cell<[Transition; 3]>,
    pub(super) active: Cell<[f32; 3]>,
}

impl Navigation {
    pub(super) fn position(&self) -> f32 {
        let [_, middle, last] = self.active.get();
        middle + 2.0 * last
    }

    pub(super) fn hover(&self, target: HoverTarget, animated: bool) {
        let now = super::super::tick();
        let mut hover = self.hover.get();
        let mut icons = self.icons.get();
        for (i, id) in BUTTONS.into_iter().enumerate() {
            let to = if target == HoverTarget::Button(id) {
                1.0
            } else {
                0.0
            };
            hover[i].retarget(now, to, if animated { 140 } else { 0 }, false);
            if i < icons.len() {
                let duration = if i == 2 { 300 } else { 320 };
                icons[i].retarget(now, to, if animated { duration } else { 0 }, true);
            }
        }
        self.hover.set(hover);
        self.icons.set(icons);
    }

    pub(super) fn tint(&self, id: u16) -> f32 {
        BUTTONS
            .iter()
            .position(|&button| button == id)
            .map_or(0.0, |i| {
                self.hover.get()[i].value(super::super::tick(), false)
            })
    }

    pub(super) unsafe fn animate(&self, hwnd: HWND, now: u64) -> bool {
        let mut hover = self.hover.get();
        let mut icons = self.icons.get();
        let mut changed = false;
        for (i, id) in BUTTONS.into_iter().enumerate() {
            let icon_changed = i < icons.len() && icons[i].tick(now);
            if hover[i].tick(now) || icon_changed {
                if let Ok(button) = control(hwnd, id as i32) {
                    scene::invalidate(button);
                }
                changed = true;
            }
        }
        self.hover.set(hover);
        self.icons.set(icons);
        changed
    }
}

impl Panel {
    pub(super) unsafe fn draw_navigation(&self, root: HWND, f: Frame) {
        let nav = &self.navigation;
        let now = crate::native::tick();
        let p = self.colors();
        let dpi = self.dpi.get();
        let k = dpi as f32 / 96.0;
        let [x, y, width, height] = design::TAB_RECT;
        let tab = |i: usize| self.area(x, y + i as i32 * design::TAB_STEP, width, height);
        let shade = mix(
            p.sidebar,
            if self.light.get() { 0 } else { 0xffffff },
            0.045,
        );
        let active = nav.active.get();
        let hover = std::array::from_fn::<_, 3, _>(|i| {
            if self.page.get() as usize != i
                && GetDlgItem(root, TABS[i] as i32).is_ok_and(|h| GetFocus() == h)
            {
                1.0
            } else {
                nav.hover.get()[i].value(now, false)
            }
        });
        for (i, &h) in hover.iter().enumerate() {
            if h > 0.0 {
                f.fill(
                    tab(i),
                    px(18, dpi),
                    mix(p.sidebar, shade, h * (1.0 - active[i])),
                );
            }
        }
        // A single floating-point shape spans the spaces between the buttons.
        let at = nav.position().clamp(0.0, 2.0);
        let start = (at as usize).min(1);
        let a = tab(start);
        let b = tab(start + 1);
        let t = at - start as f32;
        f.interpolate(a, b, t, 9.0 * k, p.selection);
        // The web sidebar fits a 24-unit SVG viewBox into a 16 DIP icon slot.
        const INSET: i32 = 10;
        const ICON: i32 = 16;
        const GAP: i32 = 9;
        let unit = ICON as f32 * k / 24.0;
        let stroke = 1.8 * unit;
        for (i, &amount) in active.iter().enumerate() {
            let r = tab(i);
            let icon = nav.icons.get()[i].value(now, true);
            let ink = mix(p.muted, p.blue, amount);
            let cx = r.left as f32 + (INSET + ICON / 2) as f32 * k;
            let cy = (r.top + r.bottom) as f32 / 2.0;
            match i {
                0 => {
                    for sign in [-1.0, 1.0] {
                        let y = cy + sign * 5.0 * unit;
                        f.line((cx - 8.0 * unit, y), (cx + 8.0 * unit, y), stroke, ink);
                        let x = cx + sign * (3.0 - icon * 6.0) * unit;
                        f.dot(x, y, 2.1 * unit + stroke / 2.0, ink, 1.0);
                    }
                }
                1 => {
                    let zoom = 1.0 + icon * 0.08;
                    let radius = 8.5 * unit * zoom;
                    f.ring(cx, cy, radius, stroke * zoom, ink);
                    f.half_disc(cx, cy, radius, icon * std::f32::consts::PI, ink);
                }
                _ => {
                    for dx in [-1.0, 1.0] {
                        for dy in [-1.0, 1.0] {
                            let gap = (4.75 + icon * 1.2) * unit;
                            f.tile(cx + dx * gap, cy + dy * gap, 6.5 * unit, stroke, ink);
                        }
                    }
                }
            }
            f.text(
                0,
                self.label(Page::LABELS[i]),
                RECT {
                    left: r.left + px(INSET + ICON + GAP, dpi),
                    ..r
                },
                mix(mix(p.muted, p.text, hover[i]), p.blue, amount),
                DT_LEFT,
            );
        }
    }
}
