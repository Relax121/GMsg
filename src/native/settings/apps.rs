use super::*;
use crate::native::APP;

impl Panel {
    pub(super) unsafe fn compose(&self, hwnd: HWND, open: bool) {
        self.set_hover(hwnd, HoverTarget::None);
        self.composing.set(open);
        self.selected_rule.set(None);
        if let Ok(feedback) = control(hwnd, SOURCE_FEEDBACK as i32) {
            set_text(feedback, "");
        }
        if !open {
            if let Ok(input) = control(hwnd, SOURCE_INPUT as i32) {
                set_text(input, "");
            }
        }
        self.update_rule_buttons(hwnd);
        let focus = if open { SOURCE_INPUT } else { SOURCE_OPEN };
        if let Ok(button) = control(hwnd, focus as i32) {
            let _ = SetFocus(button);
        }
    }

    pub(super) fn sources_height(&self) -> i32 {
        let visible = self
            .rule_rows
            .borrow()
            .len()
            .saturating_sub(self.rule_page.get() * 4)
            .min(4);
        let list = if visible == 0 && !self.composing.get() {
            66
        } else {
            visible as i32 * 42
        };
        let actions = if self.selected_rule.get().is_some() {
            34
        } else {
            0
        };
        list + actions + if self.composing.get() { 76 } else { 42 } + 36
    }

    pub(super) unsafe fn source_click(&self, hwnd: HWND, id: u16) {
        match id {
            PRESET..=PRESET_LAST => {
                if let Ok(input) = control(hwnd, SOURCE_INPUT as i32) {
                    set_text(input, PRESETS[(id - PRESET) as usize].1);
                    let _ = SetFocus(input);
                }
                return;
            }
            PREVIOUS | NEXT => {
                self.selected_rule.set(None);
                let page = self.rule_page.get();
                self.rule_page.set(if id == NEXT {
                    page + 1
                } else {
                    page.saturating_sub(1)
                });
            }
            _ => {
                self.composing.set(false);
                let index = self.rule_page.get() * 4 + (id - RULE_ROW) as usize;
                self.selected_rule
                    .set((self.selected_rule.get() != Some(index)).then_some(index));
            }
        }
        self.update_rule_buttons(hwnd);
    }

    pub(super) unsafe fn update_rule_buttons(&self, hwnd: HWND) {
        if self.page.get() != Page::Special {
            return;
        }
        let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) else {
            return;
        };
        let rows = APP
            .with(|state| {
                state
                    .try_borrow()
                    .ok()
                    .and_then(|app| app.as_ref().map(|app| app.rules.clone()))
            })
            .unwrap_or_default();
        let page = self.rule_page.get().min(rows.len().saturating_sub(1) / 4);
        self.rule_page.set(page);
        let now = crate::native::tick();
        let _ = KillTimer(hwnd, RULE_TIMER);
        if let Some(expiry) = rows
            .iter()
            .filter_map(|r| r.mute_until)
            .filter(|&t| t > now)
            .min()
        {
            SetTimer(
                hwnd,
                RULE_TIMER,
                (expiry - now).min(u32::MAX as u64) as u32,
                None,
            );
        }
        if let Some(rule) = self.selected_rule.get().and_then(|i| rows.get(i)) {
            let labels = [
                if rule.hide_body {
                    design::SOURCE_SHOW
                } else {
                    design::SOURCE_HIDE
                },
                if rule.muted(now) {
                    design::SOURCE_MUTED
                } else {
                    design::SOURCE_MUTE
                },
                if rule.blocked {
                    design::SOURCE_UNBLOCK
                } else {
                    design::SOURCE_BLOCK
                },
                design::SOURCE_REMOVE,
            ];
            for (id, label) in SOURCE_ACTIONS.into_iter().zip(labels) {
                self.set_item_text(hwnd, id, label);
            }
        } else {
            self.selected_rule.set(None);
        }
        for (n, rule) in rows.iter().skip(page * 4).take(4).enumerate() {
            if let Ok(button) = GetDlgItem(host, (RULE_ROW + n as u16) as i32) {
                set_text(button, &rule.sender);
            }
        }
        *self.rule_rows.borrow_mut() = rows;
        self.layout_sources(host);
        scene::invalidate(host);
    }

    pub(super) unsafe fn layout_sources(&self, host: HWND) {
        let page = self.rule_page.get();
        let count = self.rule_rows.borrow().len();
        let font = self.fonts.get()[4];
        let place = |id: u16, x, y, w, h, show: bool| {
            if let Ok(button) = GetDlgItem(host, id as i32) {
                if show {
                    place_control(button, self.area(26 + x, 62 + y, w, h), font, false);
                }
                let _ = ShowWindow(button, if show { SW_SHOWNA } else { SW_HIDE });
            }
        };
        let open = self.composing.get();
        let selected = self.selected_rule.get();
        let mut y = if count == 0 && !open { 66 } else { 0 };
        for i in 0..4 {
            let index = page * 4 + i;
            place(RULE_ROW + i as u16, 8, y, 442, 39, index < count);
            if index < count {
                y += 42;
            }
            if selected == Some(index) {
                for (j, id) in SOURCE_ACTIONS.into_iter().enumerate() {
                    place(id, 10 + j as i32 * 110, y, 105, 30, true);
                }
                y += 34;
            }
        }
        if selected.is_none() {
            for id in SOURCE_ACTIONS {
                place(id, 0, 0, 0, 0, false);
            }
        }
        place(SOURCE_OPEN, 0, y, 458, 40, !open);
        place(SOURCE_INPUT, 10, y, 190, 30, open);
        place(SOURCE_ADD, 206, y, 62, 30, open);
        place(SOURCE_LAST, 274, y, 104, 30, open);
        place(SOURCE_CANCEL, 384, y, 64, 30, open);
        for i in 0..5 {
            place(PRESET + i, 10 + i as i32 * 88, y + 38, 83, 28, open);
        }
        y += if open { 76 } else { 42 };
        place(SOURCE_FEEDBACK, 10, y, 350, 32, true);
        place(PREVIOUS, 366, y, 38, 32, page > 0);
        place(NEXT, 410, y, 38, 32, count > (page + 1) * 4);
    }

    pub(super) unsafe fn draw_rule(&self, drawing: Item, id: u16, pressed: bool, focused: bool) {
        let index = self.rule_page.get() * 4 + (id - RULE_ROW) as usize;
        let rows = self.rule_rows.borrow();
        let Some(rule) = rows.get(index) else {
            return;
        };
        let f = drawing.frame;
        let bounds = drawing.bounds;
        let p = self.colors();
        let selected = self.selected_rule.get() == Some(index);
        let dpi = self.dpi.get();
        let scale = |v| px(v, dpi);
        let font = 0;
        f.fill(bounds, 0, p.list);
        f.fill(
            bounds,
            scale(16),
            if pressed || selected {
                p.selection
            } else if focused {
                mix(p.field, p.selection, 0.5)
            } else {
                p.field
            },
        );
        let mut title = bounds;
        title.left = scale(36);
        title.right -= scale(136);
        controls::chevron(
            f,
            rect(0, 0, scale(36), bounds.bottom),
            dpi,
            p.blue,
            selected,
        );
        f.text(
            font,
            &rule.sender,
            title,
            p.tab_text,
            DT_LEFT | DT_END_ELLIPSIS,
        );
        let (state, color) = if rule.blocked {
            (Text("已屏蔽", "Blocked"), p.error)
        } else if rule.muted(crate::native::tick()) {
            (Text("已暂停", "Muted"), p.warning)
        } else if rule.hide_body {
            (design::SOURCE_HIDE, p.blue)
        } else {
            (Text("允许", "Allowed"), p.success)
        };
        f.text(
            font,
            self.label(state),
            rect(title.right, 0, bounds.right - scale(12), bounds.bottom),
            color,
            DT_RIGHT,
        );
    }
}
