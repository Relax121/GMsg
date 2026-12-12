//! Only the top-level settings window paints. Child HWNDs retain native
//! input, focus, accessibility, menu anchors and slider geometry.
use super::*;
use render::frame::{Image, Surface};

pub(super) struct Scene {
    surface: Surface,
    icon: Option<Image>,
}

#[derive(Clone, Copy)]
pub(super) struct Item<'a> {
    pub frame: Frame<'a>,
    pub hwnd: HWND,
    pub bounds: RECT,
    pub id: u16,
    pub focused: bool,
    pub pressed: bool,
    pub disabled: bool,
}

unsafe fn child_area(root: HWND, hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r).ok()?;
    let mut pts = [
        POINT {
            x: r.left,
            y: r.top,
        },
        POINT {
            x: r.right,
            y: r.bottom,
        },
    ];
    MapWindowPoints(HWND::default(), root, &mut pts);
    Some(rect(pts[0].x, pts[0].y, pts[1].x, pts[1].y))
}

pub(super) unsafe fn invalidate(hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
    let root = GetAncestor(hwnd, GA_ROOT);
    if root.is_invalid() {
        return;
    }
    let area = child_area(root, hwnd);
    let _ = RedrawWindow(
        root,
        area.as_ref().map(|r| r as *const RECT),
        None,
        RDW_INVALIDATE | RDW_NOERASE | RDW_NOCHILDREN,
    );
}

pub(super) unsafe fn refresh(hwnd: HWND) {
    invalidate(hwnd);
    let _ = UpdateWindow(GetAncestor(hwnd, GA_ROOT));
}

pub(super) unsafe extern "system" fn input(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let _ = ValidateRect(hwnd, None);
            return LRESULT(0);
        }
        WM_NCPAINT | WM_PRINT | WM_PRINTCLIENT => return LRESULT(0),
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(input), id);
        }
        WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | WM_CAPTURECHANGED | WM_SETTEXT | BM_SETSTATE
        | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_KEYDOWN | WM_KEYUP => {
            // Invalidate before dispatch: the command may destroy this HWND.
            if IsWindowVisible(hwnd).as_bool() {
                invalidate(hwnd);
            }
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}

impl Panel {
    unsafe fn create_scene(&self, software: bool) -> windows::core::Result<Scene> {
        let scale = self.dpi.get() as f32 / 96.0;
        let face = self.text_face();
        let display = design::UI_DISPLAY_FACE;
        let fonts = [
            (face, design::SETTINGS_FONT as f32 * scale, false),
            (display, design::VALUE_FONT as f32 * scale, true),
            (face, design::HEADING_FONT as f32 * scale, true),
            (face, 14.0 * scale, true),
            (face, 13.0 * scale, false),
            (face, 12.0 * scale, false),
            (display, 15.0 * scale, true),
            (face, 13.0 * scale, true),
        ];
        Ok(Scene {
            surface: Surface::new(&fonts, software)?,
            icon: None,
        })
    }

    pub(super) unsafe fn paint(&self, hwnd: HWND, dc: HDC) {
        if dc.is_invalid() || self.drag_layer.borrow().is_some() {
            return;
        }
        let mut dirty = RECT::default();
        GetClipBox(dc, &mut dirty);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        dirty.left = dirty.left.max(0);
        dirty.top = dirty.top.max(0);
        dirty.right = dirty.right.min(client.right);
        dirty.bottom = dirty.bottom.min(client.bottom);
        if dirty.right <= dirty.left || dirty.bottom <= dirty.top {
            return;
        }
        let saved = SaveDC(dc);
        // The IME, selection and caret belong to the real edit control.
        if self.composing.get() {
            if let Ok(edit) = control(hwnd, SOURCE_INPUT as i32) {
                if let Some(r) = child_area(hwnd, edit) {
                    ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom);
                }
            }
        }
        let mut scene = self.scene.take();
        let mut ok = false;
        for software in [false, true] {
            if scene.is_none() {
                scene = self.create_scene(software).ok();
            }
            let Some(s) = scene.as_mut() else { continue };
            let result = s.surface.draw(dc, dirty, |frame| {
                self.draw_scene(hwnd, frame, dirty, &mut s.icon);
            });
            if result.is_ok() {
                ok = true;
                break;
            }
            // Rebuild every device-dependent image along with a lost target.
            self.preview_cache.borrow_mut().take();
            scene = None;
        }
        self.scene.replace(scene);
        let _ = RestoreDC(dc, saved);
        if ok {
            self.frame_presented(hwnd);
        } else {
            // Do not leave the timer waiting for a frame that failed to submit.
            self.finish_motion();
        }
    }

    unsafe fn draw_scene(&self, hwnd: HWND, f: Frame, dirty: RECT, icon: &mut Option<Image>) {
        let p = self.colors();
        let dpi = self.dpi.get();
        let scale = |v| px(v, dpi);
        let divider = scale(design::SIDEBAR_WIDTH) - 1;
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let visible = |r: RECT| {
            dirty.left < r.right
                && dirty.right > r.left
                && dirty.top < r.bottom
                && dirty.bottom > r.top
        };
        f.fill(client, 0, p.background);
        f.fill(rect(0, 0, divider, client.bottom), 0, p.sidebar);
        f.fill(
            rect(divider, 0, divider + 1, client.bottom),
            0,
            p.sidebar_border,
        );
        let tabs = self.tabs_bounds();
        if visible(tabs) {
            self.draw_navigation(hwnd, f);
            if dirty.left >= tabs.left
                && dirty.right <= tabs.right
                && dirty.top >= tabs.top
                && dirty.bottom <= tabs.bottom
            {
                return;
            }
        }
        if dirty.top < scale(PAGE_TOP) {
            let [x, y, w, h] = design::HEADING_ICON_RECT;
            let area = self.area(x, y, w, h);
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            if icon.is_none() {
                if let Ok(bmp) = render::Bitmap::new(width, height) {
                    let _ = DrawIconEx(
                        bmp.surface().0,
                        0,
                        0,
                        crate::native::app_icon(),
                        width,
                        height,
                        0,
                        None,
                        DI_NORMAL,
                    );
                    *icon = f.upload(&bmp, false).ok();
                }
            }
            if let Some(image) = icon {
                f.image(image, area, 1.0);
            }
            f.text(
                6,
                "GMsg",
                self.area(x + w + 10, y, 75, h),
                p.tab_text,
                DT_LEFT,
            );
            f.text(
                2,
                self.label(Page::LABELS[self.page.get() as usize]),
                self.design_area(design::HEADING_RECT),
                p.tab_text,
                DT_LEFT,
            );
        }
        if dirty.bottom >= scale(510) {
            self.draw_footer(f);
        }
        let focus = GetFocus();
        let draw = |window: HWND| {
            if GetWindowLongPtrW(window, GWL_STYLE) & WS_VISIBLE.0 as isize == 0 {
                return;
            }
            let id = GetDlgCtrlID(window) as u16;
            if id == SOURCE_INPUT || TABS.contains(&id) {
                return;
            }
            let Some(area) = child_area(hwnd, window) else {
                return;
            };
            if !visible(area) {
                return;
            }
            let bounds = rect(0, 0, area.right - area.left, area.bottom - area.top);
            if bounds.right <= 0 || bounds.bottom <= 0 {
                return;
            }
            let item = Item {
                frame: f.at(area),
                hwnd: window,
                id,
                bounds,
                focused: focus == window,
                pressed: !CHOICES.contains(&id)
                    && !TRACK.contains(&id)
                    && SendMessageW(window, BM_GETSTATE, WPARAM(0), LPARAM(0)).0
                        & BST_PUSHED as isize
                        != 0,
                disabled: !IsWindowEnabled(window).as_bool(),
            };
            f.clip(area, || self.draw_control(item));
        };
        for id in [UPDATES, MINIMIZE, MUTE, RESET, UNDO, DEMO] {
            if let Ok(button) = GetDlgItem(hwnd, id as i32) {
                draw(button);
            }
        }
        let body = self.area(
            design::SIDEBAR_WIDTH,
            PAGE_TOP,
            design::WINDOW_WIDTH - design::SIDEBAR_WIDTH,
            PAGE_HEIGHT,
        );
        if !visible(body) {
            return;
        }
        let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) else {
            return;
        };
        f.clip(body, || {
            self.draw_body(f);
            // Walk back-to-front so the expanded preview covers rows below it.
            if let Ok(first) = GetWindow(host, GW_CHILD) {
                let mut next = GetWindow(first, GW_HWNDLAST);
                while let Ok(window) = next {
                    next = GetWindow(window, GW_HWNDPREV);
                    draw(window);
                }
            }
        });
    }
}

impl Panel {
    pub(super) unsafe fn draw_footer(&self, f: Frame) {
        let palette = self.colors();
        let hint = if self.undo.borrow().is_some() {
            Text("可撤销上次操作", "Undo last change")
        } else {
            match self.save_ok.get() {
                Some(false) => Text("保存失败，仅本次有效", "Save failed · session only"),
                Some(true) => Text("已保存", "Saved"),
                None => Text("更改自动保存", "Changes saved automatically"),
            }
        };
        f.text(
            5,
            self.label(hint),
            if self.page.get() == Page::Appearance {
                if self.undo.borrow().is_some() {
                    self.area(310, 520, 86, 32)
                } else {
                    self.area(310, 520, 185, 32)
                }
            } else {
                self.area(174, 520, 220, 32)
            },
            if self.save_ok.get() == Some(false) {
                palette.error
            } else if self.save_ok.get() == Some(true) {
                palette.blue
            } else {
                palette.muted
            },
            DT_LEFT | DT_END_ELLIPSIS,
        );
    }

    pub(super) unsafe fn draw_body(&self, f: Frame) {
        let dpi = self.dpi.get();
        let palette = self.colors();
        let scale = |value| px(value, dpi);

        let padding = scale(design::LIST_PADDING);
        let paint_group = |first, last| {
            let mut list = self.row_frame(first);
            list.bottom = self.row_frame(last).bottom;
            let _ = InflateRect(&mut list, padding, padding);
            f.fill(
                list,
                scale(2 * (design::ROW_RADIUS + design::LIST_PADDING)),
                palette.list,
            );
        };
        match self.page.get() {
            Page::Appearance => {}
            Page::General => {
                for (row, title) in [
                    (0, Text("通知显示", "Notification display")),
                    (design::LANGUAGE_ROW, Text("系统设置", "System settings")),
                ] {
                    f.text(
                        7,
                        self.label(title),
                        self.row_area(row, [0, -28, 440, 21]),
                        palette.muted,
                        DT_LEFT,
                    );
                }
            }
            Page::Special => {
                f.text(
                    3,
                    self.label(Text("通知来源", "Notification sources")),
                    self.area(174, 54, 300, 26),
                    palette.tab_text,
                    DT_LEFT,
                );
                let count = self.rule_rows.borrow().len();
                let count = if self.language.get() == Language::Chinese {
                    format!("{count} 个自定义应用")
                } else if count == 1 {
                    "1 custom app".into()
                } else {
                    format!("{count} custom apps")
                };
                f.text(
                    5,
                    &count,
                    self.area(474, 54, 160, 26),
                    palette.blue,
                    DT_RIGHT,
                );
                f.text(
                    4,
                    self.label(Text(
                        "仅显示 Windows 原生通知。规则只影响 GMsg 弹窗。",
                        "Only Windows notifications are shown. Rules affect GMsg pop-ups only.",
                    )),
                    self.area(174, 84, 460, 24),
                    palette.muted,
                    DT_LEFT,
                );
            }
        }
        if self.page.get() == Page::General {
            paint_group(0, design::SOUND_ROW);
            paint_group(design::LANGUAGE_ROW, self.last_row());
        } else if self.page.get() == Page::Special {
            let group = self.area(172, 112, 466, self.sources_height() + 8);
            f.fill(group, scale(28), palette.list);
        } else {
            paint_group(0, self.last_row());
        }
        if let HoverTarget::Row(row) = self.hover.get().target {
            let row = i32::from(row);
            if row <= self.last_row() && self.row_visible(row) {
                f.fill(
                    self.row_frame(row),
                    scale(2 * design::ROW_RADIUS),
                    self.row_colors(row).background,
                );
            }
        }
        let custom_position = self.config.get().anchor == Anchor::Custom;
        let labels: &[(i32, Text)] = match self.page.get() {
            Page::General => &[
                (design::REPOSITION_ROW, design::REPOSITION_TITLE),
                (design::HIDE_BODY_ROW, design::HIDE_BODY_LABEL),
                (design::STARTUP_ROW, design::STARTUP_LABEL),
            ],
            Page::Appearance | Page::Special => &[],
        };
        let font = 0;
        for &(row, label) in labels {
            if row == design::REPOSITION_ROW && !custom_position {
                continue;
            }
            f.text(
                font,
                self.label(label),
                self.row_area(row, design::ROW_LABEL_RECT),
                self.row_colors(row).text,
                DT_LEFT,
            );
        }
        if self.page.get() == Page::General {
            if self.row_visible(design::ACCESS_ROW) {
                f.text(
                    font,
                    if self.access.get().button().is_some() {
                        self.label(design::ACCESS_LABEL)
                    } else {
                        self.label(self.access.get().status())
                    },
                    self.row_area(
                        design::ACCESS_ROW,
                        if self.access.get().button().is_some() {
                            design::ROW_LABEL_RECT
                        } else {
                            [10, 0, 438, 42]
                        },
                    ),
                    self.row_colors(design::ACCESS_ROW).text,
                    DT_LEFT,
                );
            }
            let row = design::STATUS_ROW;
            f.text(
                font,
                self.label(design::NOTIFICATION_SECTION_LABEL),
                self.row_area(row, design::STATUS_TITLE_RECT),
                self.row_colors(row).text,
                DT_LEFT,
            );
            f.fill(
                self.row_area(row, design::STATUS_DOT_RECT),
                scale(7),
                self.access
                    .get()
                    .indicator(self.status.get() == self.access.get().status(), palette),
            );
        } else if self.page.get() == Page::Special {
            if self.rule_rows.borrow().is_empty() && !self.composing.get() {
                f.text(
                    5,
                    self.label(Text(
                        "添加应用可单独设置其 Windows 通知规则",
                        "Add an app to customize its Windows notifications.",
                    )),
                    self.row_area(0, [0, 28, 458, 22]),
                    palette.tertiary,
                    DT_CENTER | DT_END_ELLIPSIS,
                );
                f.text(
                    font,
                    self.label(design::SOURCE_EMPTY),
                    self.row_area(0, [0, 4, 458, 24]),
                    palette.muted,
                    DT_CENTER,
                );
            }
        }
    }
    unsafe fn draw_switch(&self, drawing: Item, focused: bool, enabled: bool, status: Text) {
        let palette = self.colors();
        let f = drawing.frame;
        let bounds = drawing.bounds;
        let dpi = self.dpi.get();
        let sx = |value| px(value, dpi);
        let id = drawing.id;
        let pressed = drawing.pressed;
        let row = self.control_row_colors(id);
        let disabled = drawing.disabled;
        let opacity = if disabled { 0.58 } else { 1.0 };
        let color = |ink| mix(row.background, ink, opacity);
        let (position, tint) = self.switch_amount(id, enabled);
        let track = mix(palette.switch_off, palette.switch_on, tint);
        let track = color(if pressed {
            mix(track, palette.pressed, 0.12)
        } else if focused {
            mix(track, row.control_text, 0.14)
        } else {
            track
        });
        let scale = dpi as f32 / 96.0;
        let left = bounds.right as f32 - 47.0 * scale;
        let cy = (bounds.top + bounds.bottom) as f32 * 0.5;
        let cx = left + (12.0 + 18.0 * position) * scale;

        f.line(
            (left + 12.0 * scale, cy),
            (left + 30.0 * scale, cy),
            24.0 * scale,
            track,
        );
        f.dot(cx, cy + scale, 10.5 * scale, 0, 0.16 * opacity);
        f.dot(cx, cy, 10.0 * scale, 0xffffff, opacity);
        if !matches!(status, design::STARTUP_ON | design::STARTUP_OFF) {
            let mut status_bounds = bounds;
            status_bounds.right = left.floor() as i32 - sx(8);
            f.text(
                4,
                self.label(status),
                status_bounds,
                if disabled {
                    color(palette.muted)
                } else {
                    row.control_text
                },
                DT_RIGHT | DT_END_ELLIPSIS,
            );
        }
    }
    pub(super) unsafe fn draw_control(&self, drawing: Item) {
        let palette = self.colors();
        let Item {
            frame: f,
            hwnd,
            bounds,
            id,
            focused,
            pressed,
            ..
        } = drawing;
        let dpi = self.dpi.get();
        let row = self.control_row_colors(id);
        if let Some(index) = VALUE.iter().position(|&v| v == id) {
            f.text(
                1,
                &self.format_value(index, slider_values(self.config.get())[index]),
                bounds,
                row.text,
                DT_RIGHT,
            );
            return;
        }
        if TRACK.contains(&id) {
            self.draw_slider(drawing);
            return;
        }
        if CHOICES.contains(&id) {
            if controls::segmented(id) {
                controls::draw_segment(self, drawing, &row);
            } else {
                let scale = |v| px(v, dpi);
                let mut label = [0u16; 96];
                let n = GetWindowTextW(hwnd, &mut label) as usize;
                f.fill(bounds, scale(16), row.field);
                f.text(
                    4,
                    &String::from_utf16_lossy(&label[..n]),
                    dropdown::label_area(bounds, dpi),
                    row.control_text,
                    DT_CENTER,
                );
                if !drawing.disabled {
                    controls::chevron(
                        f,
                        rect(bounds.right - scale(32), 0, bounds.right, bounds.bottom),
                        dpi,
                        if focused {
                            row.control_text
                        } else {
                            row.detail
                        },
                        dropdown::is_open(hwnd),
                    );
                }
            }
            return;
        }
        if SLIDER_LABEL_IDS.contains(&id) || CHOICE_LABEL_IDS.contains(&id) || id == SOURCE_FEEDBACK
        {
            let mut label = [0u16; 256];
            let n = GetWindowTextW(hwnd, &mut label) as usize;
            f.text(
                if id == SOURCE_FEEDBACK { 4 } else { 0 },
                &String::from_utf16_lossy(&label[..n]),
                bounds,
                row.text,
                DT_LEFT,
            );
            return;
        }
        match id {
            STARTUP => {
                let state = self.startup.get();
                self.draw_switch(
                    drawing,
                    focused,
                    self.resolved_startup.get() == startup::State::On,
                    state.label(),
                );
            }
            HIDE_BODY => {
                let enabled = self.card_options.get().hide_body;
                self.draw_switch(drawing, focused, enabled, switch_state(enabled));
            }
            PREVIEW_SURFACE => self.paint_preview(drawing),
            MUTE | UNDO | MINIMIZE => self.draw_header_button(drawing, id, pressed, focused),
            DEMO => {
                let scale = |value| px(value, dpi);
                f.fill(bounds, 0, palette.background);
                f.fill(
                    bounds,
                    scale(2 * design::ROW_RADIUS),
                    if pressed {
                        0x1450aa
                    } else {
                        mix(0x226bd6, 0x2065c9, self.navigation.tint(DEMO))
                    },
                );
                f.text(
                    4,
                    self.label(design::SAMPLE_TEST_LABEL),
                    bounds,
                    0xffffff,
                    DT_CENTER,
                );
                if focused {
                    draw_focus(f, bounds, dpi);
                }
            }
            UPDATES => {
                let (label, opacity) = self.update_feedback();
                let hover = self.navigation.tint(UPDATES);
                let show_action = hover > 0.5 || focused || self.update_started.get().is_some();
                let value = if show_action {
                    self.label(label)
                } else {
                    concat!("v", env!("CARGO_PKG_VERSION"))
                };
                let background = if pressed {
                    palette.pressed
                } else {
                    mix(palette.sidebar, palette.field, hover)
                };
                let ink = mix(palette.tertiary, palette.muted, hover);

                let mut face = bounds;
                let font = 5;
                let n = value
                    .chars()
                    .map(|c| if c.is_ascii() { 7 } else { 12 })
                    .sum::<i32>();
                face.right = px(n + 16, dpi).min(bounds.right);
                f.fill(bounds, 0, palette.sidebar);
                f.fill(face, px(28, dpi), background);
                f.text(
                    font,
                    value,
                    face,
                    mix(background, ink, opacity),
                    DT_CENTER | DT_END_ELLIPSIS,
                );
                if focused {
                    draw_focus(f, face, dpi);
                }
            }
            RESET => {
                let color = if pressed {
                    palette.pressed
                } else {
                    mix(
                        palette.background,
                        palette.field,
                        self.navigation.tint(RESET),
                    )
                };
                f.fill(bounds, 0, palette.background);
                f.fill(bounds, px(16, dpi), color);
                f.text(
                    4,
                    self.label(design::RESET_APPEARANCE),
                    bounds,
                    palette.muted,
                    DT_CENTER,
                );
                if focused {
                    draw_focus(f, bounds, dpi);
                }
            }
            STATUS => {
                let arrow = bounds.right - px(18, dpi);
                {
                    f.fill(bounds, 0, row.background);
                    f.text(
                        5,
                        self.label(self.status.get()),
                        RECT {
                            right: arrow,
                            ..bounds
                        },
                        row.detail,
                        DT_LEFT | DT_END_ELLIPSIS,
                    );
                    controls::chevron(
                        f,
                        RECT {
                            left: arrow,
                            ..bounds
                        },
                        dpi,
                        row.detail,
                        self.permission_open.get(),
                    );
                    if focused {
                        draw_focus(f, bounds, dpi);
                    }
                }
            }
            ACCESS | SYSTEM_NOTIFICATIONS | REPOSITION => {
                f.fill(bounds, 0, row.background);
                let label = match id {
                    REPOSITION => Some(design::REPOSITION_LABEL),
                    SYSTEM_NOTIFICATIONS => Some(design::SYSTEM_NOTIFICATIONS_ACTION),
                    _ => self.access.get().button(),
                }
                .map_or("", |label| self.label(label));
                let face = if pressed { palette.pressed } else { row.field };
                f.fill(bounds, px(16, dpi), face);
                f.text(4, label, bounds, row.control_text, DT_CENTER);
                if focused {
                    draw_focus(f, bounds, dpi);
                }
            }
            RULE_ROW..=RULE_LAST => self.draw_rule(drawing, id, pressed, focused),
            SOURCE_OPEN => {
                f.fill(bounds, 0, palette.list);
                let color = if pressed {
                    palette.selection
                } else {
                    mix(palette.list, palette.selection, self.navigation.tint(id))
                };
                f.fill(bounds, px(16, dpi), color);
                let x = px(17, dpi);
                let y = bounds.bottom / 2;
                let a = px(5, dpi);
                let b = px(1, dpi);
                f.fill(rect(x - a, y - b, x + a, y + b), 2 * b, palette.blue);
                f.fill(rect(x - b, y - a, x + b, y + a), 2 * b, palette.blue);
                f.text(
                    0,
                    self.label(Text("添加应用", "Add app")),
                    RECT {
                        left: px(32, dpi),
                        ..bounds
                    },
                    palette.blue,
                    DT_LEFT,
                );
                if focused {
                    draw_focus(f, bounds, dpi);
                }
            }
            SOURCE_ADD
            | SOURCE_CANCEL
            | SOURCE_LAST
            | SOURCE_HIDE
            | SOURCE_MUTE
            | SOURCE_BLOCK
            | SOURCE_REMOVE
            | PREVIOUS
            | NEXT
            | PRESET..=PRESET_LAST => {
                f.fill(bounds, 0, row.background);
                let disabled = drawing.disabled;
                let face = if id == SOURCE_ADD {
                    if pressed {
                        0x1450aa
                    } else {
                        0x226bd6
                    }
                } else if pressed {
                    palette.pressed
                } else {
                    row.field
                };
                f.fill(bounds, px(14, dpi), face);
                let mut label = [0; 96];
                let length = GetWindowTextW(drawing.hwnd, &mut label) as usize;
                let color = if disabled {
                    palette.muted
                } else if id == SOURCE_ADD {
                    0xffffff
                } else {
                    row.control_text
                };
                f.text(
                    4,
                    &String::from_utf16_lossy(&label[..length]),
                    bounds,
                    color,
                    DT_CENTER,
                );
                if focused {
                    draw_focus(f, bounds, dpi);
                }
            }

            _ => {}
        }
    }
    unsafe fn draw_slider(&self, item: Item) {
        let slider = item.hwnd;
        let f = item.frame;
        let palette = self.colors();
        let bounds = item.bounds;
        let mut channel = RECT::default();
        let mut thumb = RECT::default();
        SendMessageW(
            slider,
            TBM_GETCHANNELRECT,
            WPARAM(0),
            LPARAM((&mut channel as *mut RECT) as isize),
        );
        SendMessageW(
            slider,
            TBM_GETTHUMBRECT,
            WPARAM(0),
            LPARAM((&mut thumb as *mut RECT) as isize),
        );
        let dpi = self.dpi.get();
        let scale = |value| px(value, dpi);
        let factor = dpi as f32 / 96.0;
        let radius = if GetCapture() == slider { 9.28 } else { 8.0 } * factor;
        let halo = radius + 2.5 * factor;
        let margin = halo.min(bounds.right as f32 * 0.5);
        let x =
            ((thumb.left + thumb.right) as f32 * 0.5).clamp(margin, bounds.right as f32 - margin);
        let y = (bounds.top + bounds.bottom) as f32 * 0.5;
        let half_track = scale(2);
        let top = y.round() as i32 - half_track;
        let bottom = top + 2 * half_track;

        f.fill(
            rect(channel.left, top, channel.right, bottom),
            2 * half_track,
            palette.switch_off,
        );
        if x > channel.left as f32 {
            f.fill(
                rect(channel.left, top, x.round() as i32, bottom),
                2 * half_track,
                palette.switch_on,
            );
        }

        if GetFocus() == slider {
            f.dot(x, y, halo, palette.switch_on, 0.35);
        }
        f.dot(x, y + factor, radius + 0.6 * factor, 0, 0.13);
        f.dot(x, y, radius, 0xffffff, 1.0);
    }
}
