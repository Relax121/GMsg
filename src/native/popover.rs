//! Short-lived popups. Card menus must never activate the controller window.
use super::settings::{fill, text};
use super::*;

pub(super) const CLASS: PCWSTR = w!("GMsg.Popover");
const MUTE: isize = 1;
const BLOCK: isize = 2;
const CLEAR: isize = 3;
const SETTINGS: isize = 4;
const FIRST: isize = 10;

struct Row {
    label: String,
    detail: String,
    action: isize,
}

struct Popup {
    owner: HWND,
    light: bool,
    dpi: u32,
    font: HFONT,
    small: HFONT,
    rows: Vec<Row>,
    hot: std::cell::Cell<Option<usize>>,
    menu: bool,
}

impl Drop for Popup {
    fn drop(&mut self) {
        settings::smooth::release();
        unsafe {
            let _ = DeleteObject(self.font);
            let _ = DeleteObject(self.small);
        }
    }
}

impl Popup {
    fn row_height(&self, row: &Row) -> i32 {
        px(if row.detail.is_empty() { 34 } else { 52 }, self.dpi)
    }

    fn hit(&self, y: i32) -> Option<usize> {
        let mut top = px(6, self.dpi);
        for (i, row) in self.rows.iter().enumerate() {
            let bottom = top + self.row_height(row);
            if y >= top && y < bottom && row.action != 0 {
                return Some(i);
            }
            top = bottom;
        }
        None
    }

    unsafe fn draw(&self, hwnd: HWND) {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let p = design::palette(self.light);
        let scale = |n| px(n, self.dpi);
        fill(dc, rect, 0, p.list);
        rect.left += scale(6);
        rect.right -= scale(6);
        rect.top = scale(6);
        for (i, row) in self.rows.iter().enumerate() {
            rect.bottom = rect.top + self.row_height(row);
            if self.hot.get() == Some(i) {
                fill(dc, rect, scale(14), p.selection);
            }
            let mut label = rect;
            label.left += scale(10);
            label.right -= scale(10);
            if !row.detail.is_empty() {
                label.bottom = label.top + scale(26);
                let mut detail = label;
                detail.top = label.bottom;
                detail.bottom = rect.bottom - scale(4);
                text(
                    dc,
                    self.small,
                    &row.detail,
                    detail,
                    p.muted,
                    DT_LEFT | DT_END_ELLIPSIS,
                );
            }
            let color = match row.action {
                BLOCK => p.error,
                CLEAR | SETTINGS => p.blue,
                _ => p.tab_text,
            };
            text(
                dc,
                self.font,
                &row.label,
                label,
                color,
                DT_LEFT | DT_END_ELLIPSIS,
            );
            rect.top = rect.bottom;
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Popup;
    if msg == WM_NCDESTROY && !pointer.is_null() {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(pointer));
        return DefWindowProcW(hwnd, msg, w, l);
    }
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    let Some(popup) = pointer.as_ref() else {
        return DefWindowProcW(hwnd, msg, w, l);
    };
    let send = |action| {
        let _ = PostMessageW(
            popup.owner,
            POPUP_ACTION,
            WPARAM(hwnd.0 as usize),
            LPARAM(action),
        );
    };
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => popup.draw(hwnd),
        WM_SETCURSOR => {
            let mut point = POINT::default();
            if GetCursorPos(&mut point).is_ok()
                && ScreenToClient(hwnd, &mut point).as_bool()
                && popup.hit(point.y).is_some()
                && hand_cursor(hwnd, w, l)
            {
                return LRESULT(1);
            }
            return DefWindowProcW(hwnd, msg, w, l);
        }
        WM_MOUSEMOVE => {
            let _ = KillTimer(hwnd, 1);
            track_hover(hwnd);
            let hot = popup.hit((l.0 >> 16) as i16 as i32);
            if hot != popup.hot.replace(hot) {
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        WM_MOUSELEAVE => {
            let _ = RemovePropW(hwnd, w!("GMsg.Hover"));
            popup.hot.set(None);
            let _ = InvalidateRect(hwnd, None, false);
            if popup.menu {
                SetTimer(hwnd, 1, 350, None);
            }
        }
        WM_LBUTTONUP => {
            if let Some(index) = popup.hit((l.0 >> 16) as i16 as i32) {
                send(popup.rows[index].action);
            }
        }
        WM_TIMER | WM_CLOSE | WM_RBUTTONUP => send(0),
        WM_KILLFOCUS if !popup.menu => send(0),
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => send(0),
        WM_KEYDOWN if w.0 == VK_RETURN.0 as usize => {
            if let Some(index) = popup.hot.get() {
                send(popup.rows[index].action);
            }
        }
        WM_KEYDOWN if w.0 == VK_UP.0 as usize || w.0 == VK_DOWN.0 as usize => {
            let n = popup.rows.len();
            let down = w.0 == VK_DOWN.0 as usize;
            let mut i = popup.hot.get().unwrap_or(if down { n - 1 } else { 0 });
            for _ in 0..n {
                i = (i + if down { 1 } else { n - 1 }) % n;
                if popup.rows[i].action != 0 {
                    popup.hot.set(Some(i));
                    let _ = InvalidateRect(hwnd, None, false);
                    break;
                }
            }
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    LRESULT(0)
}

impl App {
    pub(super) fn dismiss_popup(&mut self) {
        self.menu_card = HWND::default();
        self.tray_open = false;
        let old = std::mem::take(&mut self.popup);
        if !old.is_invalid() {
            unsafe {
                let _ = DestroyWindow(old);
            }
        }
    }

    pub(super) fn close_card_menu(&mut self) {
        if !self.menu_card.is_invalid() {
            self.dismiss_popup();
        }
    }

    unsafe fn popup_rows(&mut self, rows: Vec<Row>, menu: bool) -> Result<HWND> {
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor)?;
        if !menu {
            let target = NOTIFYICONIDENTIFIER {
                cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            if let Ok(bounds) = Shell_NotifyIconGetRect(&target) {
                cursor.x = bounds.right;
                cursor.y = bounds.top;
            }
        }
        let (work, dpi) = monitor_area(MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST))
            .ok_or_else(windows::core::Error::from_win32)?;
        let popup = Box::new(Popup {
            owner: self.hwnd,
            dpi,
            light: self.light,
            font: ui_font(14, dpi, 500, design::UI_TEXT_FACE),
            small: ui_font(12, dpi, 400, design::UI_TEXT_FACE),
            rows,
            hot: Default::default(),
            menu,
        });
        let width = px(if menu { 192 } else { 296 }, dpi).min(work.right - work.left);
        let height = (px(12, dpi) + popup.rows.iter().map(|r| popup.row_height(r)).sum::<i32>())
            .min(work.bottom - work.top);
        let (x, y) = if menu {
            (cursor.x - px(8, dpi), cursor.y - px(8, dpi))
        } else {
            (cursor.x - width, cursor.y - height - px(6, dpi))
        };
        let mut ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        if menu {
            ex |= WS_EX_NOACTIVATE;
        }
        let hwnd = CreateWindowExW(
            ex,
            CLASS,
            NAME,
            WS_POPUP | WS_BORDER,
            x.clamp(work.left, work.right - width),
            y.clamp(work.top, work.bottom - height),
            width,
            height,
            None,
            None,
            instance(),
            None,
        )?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(popup) as isize);
        let _ = ShowWindow(hwnd, if menu { SW_SHOWNOACTIVATE } else { SW_SHOW });
        if menu {
            SetTimer(hwnd, 1, 3000, None);
        } else {
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
        }
        Ok(hwnd)
    }

    pub(super) fn open_card_menu(&mut self, hwnd: HWND) {
        if self.clock.exit.is_some()
            || !self
                .cards
                .iter()
                .flatten()
                .enumerate()
                .any(|(i, c)| c.hwnd == hwnd && (i == 0 || self.clock.expanded))
        {
            return;
        }
        self.dismiss_popup();
        let rows = [
            (design::SOURCE_MUTE, MUTE),
            (Text("屏蔽该应用", "Block this app"), BLOCK),
        ]
        .map(|(label, action)| Row {
            label: label.get(self.language).into(),
            detail: String::new(),
            action,
        });
        if let Ok(window) = unsafe { self.popup_rows(Vec::from(rows), true) } {
            self.popup = window;
            self.menu_card = hwnd;
            self.refresh();
        }
    }

    pub(super) fn open_recent(&mut self) {
        let closing = self.tray_open;
        self.dismiss_popup();
        if !closing {
            let row = |label: Text, action| Row {
                label: label.get(self.language).into(),
                detail: String::new(),
                action,
            };
            let mut rows = vec![row(design::RECENT_LABEL, 0)];
            if self.recent.is_empty() {
                rows.push(row(design::RECENT_EMPTY, 0));
            } else {
                for item in &self.recent {
                    rows.push(Row {
                        label: format!("{}     {}", item.app, item.time),
                        detail: if item.body.is_empty() {
                            design::HIDDEN_BODY.get(self.language).into()
                        } else {
                            item.body.clone()
                        },
                        action: FIRST + item.id as isize,
                    });
                }
                rows.push(row(design::RECENT_READ, CLEAR));
            }
            rows.push(row(design::HEADING, SETTINGS));
            if let Ok(window) = unsafe { self.popup_rows(rows, false) } {
                self.popup = window;
                self.tray_open = true;
            }
        }
        self.refresh();
    }

    pub(super) fn popup_action(&mut self, window: HWND, action: isize) {
        if self.popup != window || window.is_invalid() {
            return;
        }
        let target = self.menu_card;
        self.dismiss_popup();
        match action {
            MUTE | BLOCK => {
                if let Some(index) = self
                    .cards
                    .iter()
                    .position(|slot| slot.as_ref().is_some_and(|c| c.hwnd == target))
                {
                    let sender = self.cards[index]
                        .as_ref()
                        .unwrap()
                        .notice
                        .rule_sender()
                        .to_owned();
                    if sender.is_empty() {
                        // A synthetic card cannot create a real rule.
                        self.cards[index] = None;
                    } else {
                        let saved = self.change_rules(
                            |rules| {
                                let i = if let Some(rule) = rules::find(rules, &sender) {
                                    rules.iter().position(|r| std::ptr::eq(r, rule)).unwrap()
                                } else {
                                    if rules.len() >= rules::LIMIT {
                                        return false;
                                    }
                                    let Some(new) = rules::Rule::new(&sender) else {
                                        return false;
                                    };
                                    rules.push(new);
                                    rules.len() - 1
                                };
                                if action == BLOCK {
                                    rules[i].blocked = true;
                                } else {
                                    rules[i].mute_until = Some(tick() + 3_600_000);
                                }
                                true
                            },
                            action == BLOCK,
                        );
                        if !saved {
                            tray::settings(self.hwnd, false);
                        }
                        if !self.panel.is_invalid() {
                            unsafe {
                                let _ = PostMessageW(
                                    self.panel,
                                    RULES_UPDATED,
                                    WPARAM(saved as usize),
                                    LPARAM(0),
                                );
                            }
                        }
                    }
                }
            }
            CLEAR => {
                self.message(RECENT_READ, WPARAM(0), LPARAM(0));
            }
            SETTINGS => tray::settings(self.hwnd, false),
            n if n >= FIRST => {
                self.message(RECENT_OPEN, WPARAM((n - FIRST) as usize), LPARAM(0));
            }
            _ => {}
        }
        self.refresh();
    }
}
