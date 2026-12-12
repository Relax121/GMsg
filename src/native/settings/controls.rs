use super::*;
use crate::native::{self, rules, APP};

pub(super) unsafe fn chevron(f: Frame, area: RECT, dpi: u32, ink: u32, up: bool) {
    let cx = (area.left + area.right) as f32 * 0.5;
    let cy = (area.top + area.bottom) as f32 * 0.5;
    let scale = dpi as f32 / 96.0;
    let dy = if up { -2.0 } else { 2.0 } * scale;
    for dx in [-4.0, 4.0] {
        f.line((cx + dx * scale, cy - dy), (cx, cy + dy), 1.5 * scale, ink);
    }
}
const SWITCH_IDS: [u16; 2] = [STARTUP, HIDE_BODY];
const SWITCH_MS: u64 = 180;

#[derive(Clone, Copy)]
pub(super) struct SwitchMotion {
    start: u64,
    position: f32,
    tint: f32,
}

impl Panel {
    pub(super) unsafe fn offer_undo(&self, hwnd: HWND, undo: Undo) {
        *self.undo.borrow_mut() = Some(undo);
        if let Ok(button) = control(hwnd, UNDO as i32) {
            let _ = ShowWindow(button, SW_SHOWNA);
        }
        let _ = InvalidateRect(hwnd, Some(&self.area(170, 515, 325, 48)), false);
        SetTimer(hwnd, UNDO_TIMER, 5000, None);
    }

    pub(super) unsafe fn clear_undo(&self, hwnd: HWND) {
        let _ = KillTimer(hwnd, UNDO_TIMER);
        self.undo.borrow_mut().take();
        if let Ok(button) = control(hwnd, UNDO as i32) {
            let _ = ShowWindow(button, SW_HIDE);
        }
        let _ = InvalidateRect(hwnd, Some(&self.area(170, 515, 325, 48)), false);
    }

    pub(super) unsafe fn undo_last(&self, hwnd: HWND) {
        let undo = self.undo.borrow_mut().take();
        self.clear_undo(hwnd);
        match undo {
            Some(Undo::Appearance(config, limit)) => self.apply_appearance(hwnd, config, limit),
            Some(Undo::Rule(index, rule)) => {
                let ok = APP.with_borrow_mut(|state| {
                    state.as_mut().is_some_and(|app| {
                        app.change_rules(
                            |items| {
                                if rules::find(items, &rule.sender).is_some()
                                    || items.len() >= rules::LIMIT
                                {
                                    return false;
                                }
                                items.insert(index.min(items.len()), rule);
                                true
                            },
                            true,
                        )
                    })
                });
                if ok {
                    self.rule_page.set(index / 4);
                    self.selected_rule.set(Some(index));
                    self.update_rule_buttons(hwnd);
                } else {
                    self.set_item_text(hwnd, SOURCE_FEEDBACK, design::SOURCE_ERROR);
                }
            }
            None => {}
        }
    }

    pub(super) unsafe fn mute_options(&self, hwnd: HWND) {
        let Ok(button) = control(hwnd, MUTE as i32) else {
            return;
        };
        let paused = APP.with_borrow(|app| app.as_ref().is_some_and(|a| a.paused));
        let choices = if paused {
            vec![(3, design::RESUME_LABEL)]
        } else {
            vec![
                (1, design::PAUSE_HOUR),
                (2, design::PAUSE_TODAY),
                (3, design::PAUSE_UNTIL_RESUMED),
            ]
        };
        let items = choices
            .into_iter()
            .map(|(id, label)| (id, self.label(label).to_owned()))
            .collect();
        let owner = self.controller;
        let Some(action) = self.track_menu(hwnd, button, items, None) else {
            return;
        };
        let msg = if action == 3 {
            native::TOGGLE_PAUSE
        } else {
            native::TIMED_PAUSE
        };
        let _ = PostMessageW(owner, msg, WPARAM(action), LPARAM(0));
    }

    pub(super) unsafe fn draw_header_button(
        &self,
        drawing: Item,
        id: u16,
        pressed: bool,
        focused: bool,
    ) {
        let f = drawing.frame;
        let bounds = drawing.bounds;
        let p = self.colors();
        let dpi = self.dpi.get();
        let hover = self.navigation.tint(id);
        f.fill(bounds, 0, p.background);
        if id == MINIMIZE {
            f.fill(
                bounds,
                px(16, dpi),
                if pressed {
                    p.pressed
                } else {
                    mix(p.background, p.field, hover)
                },
            );
            let x = bounds.right / 2;
            let y = bounds.bottom / 2;
            let dx = px(if pressed { 4 } else { 5 }, dpi);
            let h = px(2, dpi);
            f.fill(
                rect(x - dx, y - h / 2, x + dx, y - h / 2 + h),
                h,
                mix(p.muted, p.tab_text, hover),
            );
            if focused {
                draw_focus(f, bounds, dpi);
            }
            return;
        }
        let paused = matches!(
            self.status.get(),
            design::PAUSED_STATUS | design::DND_STATUS
        );
        let (label, color) = if id == UNDO {
            (Text("撤销", "Undo"), p.blue)
        } else if paused {
            (Text("已暂停", "Paused"), p.warning)
        } else if self.access.get() == Access::Preview {
            (Text("便携预览", "Preview"), p.blue)
        } else if matches!(
            self.access.get(),
            Access::Denied | Access::NeedsConsent | Access::Retry
        ) {
            (Text("未授权", "No access"), p.warning)
        } else {
            (Text("通知正常", "Active"), p.blue)
        };
        let tint = if self.light.get() {
            0.11 + 0.07 * hover
        } else {
            0.16 + 0.09 * hover
        };
        let accent = if color == p.blue {
            if self.light.get() {
                0x007aff
            } else {
                0x0a84ff
            }
        } else {
            color
        };
        f.fill(
            bounds,
            px(if id == MUTE { 28 } else { 14 }, dpi),
            mix(p.background, accent, if pressed { 0.26 } else { tint }),
        );
        let mut label_bounds = bounds;
        if id == MUTE {
            let mid = bounds.bottom / 2;
            let radius = px(3, dpi);
            let x = px(14, dpi);
            f.fill(
                rect(x - radius, mid - radius, x + radius, mid + radius),
                radius * 2,
                color,
            );
            chevron(
                f,
                rect(bounds.right - px(32, dpi), 0, bounds.right, bounds.bottom),
                dpi,
                color,
                self.menu_open(drawing.hwnd),
            );
            label_bounds.left += px(18, dpi);
            label_bounds.right -= px(21, dpi);
        }
        f.text(4, self.label(label), label_bounds, color, DT_CENTER);
        if focused {
            draw_focus(f, bounds, dpi);
        }
    }

    pub(super) unsafe fn animate_switch(&self, hwnd: HWND, id: u16, old: bool) {
        let Some(index) = SWITCH_IDS.iter().position(|&key| key == id) else {
            return;
        };
        let mut motions = self.switch_motion.get();
        let (position, tint) = self.switch_amount(id, old);
        motions[index] = if native::animations_enabled()
            && control(hwnd, id as i32).is_ok()
            && self.request_motion(hwnd)
        {
            Some(SwitchMotion {
                start: native::tick(),
                position,
                tint,
            })
        } else {
            None
        };
        self.switch_motion.set(motions);
    }

    pub(super) fn switch_amount(&self, id: u16, enabled: bool) -> (f32, f32) {
        let to = u8::from(enabled) as f32;
        let motion = SWITCH_IDS
            .iter()
            .position(|&key| key == id)
            .and_then(|index| self.switch_motion.get()[index]);
        let Some(motion) = motion else {
            return (to, to);
        };
        let t = native::tick().saturating_sub(motion.start) as f32 / SWITCH_MS as f32;
        // Match the web toggle's transform and background-color curves independently.
        (
            motion.position + (to - motion.position) * crate::core::stack::ease(t),
            motion.tint + (to - motion.tint) * navigation::css_ease(t, false),
        )
    }

    pub(super) unsafe fn step_switches(&self, hwnd: HWND, now: u64) -> bool {
        let mut motions = self.switch_motion.get();
        for (id, slot) in SWITCH_IDS.into_iter().zip(motions.iter_mut()) {
            let Some(motion) = *slot else {
                continue;
            };
            if now.saturating_sub(motion.start) >= SWITCH_MS {
                *slot = None;
            }
            if let Ok(button) = control(hwnd, id as i32) {
                scene::invalidate(button);
            } else {
                *slot = None;
            }
        }
        self.switch_motion.set(motions);
        motions.iter().any(Option::is_some)
    }
}

pub(super) fn segmented(id: u16) -> bool {
    matches!(id, THEME | DENSITY | STACK | SOUND | LANGUAGE)
}

fn visual(id: u16, index: usize) -> usize {
    if id == DENSITY {
        1 - index.min(1)
    } else {
        index
    }
}

pub(super) unsafe fn select(hwnd: HWND, id: u16, x: i32) {
    let mut bounds = RECT::default();
    let _ = GetClientRect(hwnd, &mut bounds);
    let count = options(id).len();
    let pos = (x.max(0) as usize * count / bounds.right.max(1) as usize).min(count - 1);
    let index = visual(id, pos);
    let _ = SetFocus(hwnd);
    let old = SendMessageW(hwnd, CB_GETCURSEL, WPARAM(0), LPARAM(0))
        .0
        .max(0) as usize;
    if old == index {
        return;
    }
    let root = GetAncestor(hwnd, GA_ROOT);
    if let Some(panel) = (GetWindowLongPtrW(root, GWLP_USERDATA) as *const Panel).as_ref() {
        if let Some(slot) = CHOICES.iter().position(|&choice| choice == id) {
            let mut motions = panel.segment_motion.get();
            motions[slot] = if native::animations_enabled() && panel.request_motion(root) {
                Some(Segment {
                    start: native::tick(),
                    from: panel.segment_position(id, old),
                })
            } else {
                None
            };
            panel.segment_motion.set(motions);
        }
    }
    SendMessageW(hwnd, CB_SETCURSEL, WPARAM(index), LPARAM(0));
    if let Ok(page) = GetParent(hwnd) {
        SendMessageW(
            page,
            WM_COMMAND,
            WPARAM(id as usize | ((CBN_SELCHANGE as usize) << 16)),
            LPARAM(hwnd.0 as isize),
        );
    }
}

#[derive(Clone, Copy)]
pub(super) struct Segment {
    start: u64,
    from: f32,
}
const SEGMENT_MS: u64 = 180;

impl Panel {
    fn segment_position(&self, id: u16, index: usize) -> f32 {
        let target = visual(id, index) as f32;
        let Some(motion) = CHOICES
            .iter()
            .position(|&choice| choice == id)
            .and_then(|i| self.segment_motion.get()[i])
        else {
            return target;
        };
        let t = native::tick().saturating_sub(motion.start) as f32 / SEGMENT_MS as f32;
        motion.from + (target - motion.from) * crate::core::stack::ease(t)
    }

    pub(super) unsafe fn step_segments(&self, hwnd: HWND, now: u64) -> bool {
        let mut motions = self.segment_motion.get();
        for (id, slot) in CHOICES.into_iter().zip(&mut motions) {
            let Some(m) = *slot else {
                continue;
            };
            if now.saturating_sub(m.start) >= SEGMENT_MS {
                *slot = None;
            }
            if let Ok(button) = control(hwnd, id as i32) {
                scene::invalidate(button);
            }
        }
        self.segment_motion.set(motions);
        motions.iter().any(Option::is_some)
    }
}

pub(super) unsafe fn draw_segment(panel: &Panel, item: Item, row: &RowColors) {
    let Item {
        frame: f,
        hwnd,
        id,
        bounds,
        ..
    } = item;
    let font = 4;
    let dpi = panel.dpi.get();
    let palette = panel.colors();
    let language = panel.language.get();
    let labels = options(id);
    let current = SendMessageW(hwnd, CB_GETCURSEL, WPARAM(0), LPARAM(0))
        .0
        .max(0) as usize;
    let inset = px(2, dpi);
    let width = (bounds.right - inset * 2) as f32 / labels.len() as f32;
    let part = |i: f32| {
        rect(
            inset + (i * width).round() as i32,
            inset,
            inset + ((i + 1.0) * width).round() as i32,
            bounds.bottom - inset,
        )
    };
    f.fill(bounds, 0, row.background);
    f.fill(bounds, px(16, dpi), row.field);
    let at = panel.segment_position(id, current);
    f.interpolate(
        part(at.floor()),
        part(at.ceil()),
        at.fract(),
        6.0 * dpi as f32 / 96.0,
        if GetFocus() == hwnd {
            mix(palette.selection, palette.blue, 0.1)
        } else {
            palette.selection
        },
    );
    for (index, &label) in labels.iter().enumerate() {
        let value = match (id, index, language) {
            (THEME | SOUND, 0, Language::English) => "System",
            (LANGUAGE, 0, _) => "简体中文",
            (DENSITY, 1, Language::English) => "Single",
            (DENSITY, 0, Language::English) => "Double",
            _ => label.get(language),
        };
        f.text(
            font,
            value,
            part(visual(id, index) as f32),
            if index == current {
                palette.blue
            } else {
                row.control_text
            },
            DT_CENTER | DT_END_ELLIPSIS,
        );
    }
}
