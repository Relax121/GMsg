use std::{cell::Cell, io::Write, mem::size_of, num::NonZeroU32, path::Path, time::Instant};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{
            Dwm::{
                DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
            },
            Gdi::*,
        },
        System::SystemServices::{SS_CENTERIMAGE, SS_OWNERDRAW},
        UI::{
            Controls::*,
            HiDpi::*,
            Input::KeyboardAndMouse::{
                EnableWindow, GetCapture, GetFocus, SetFocus, TrackMouseEvent, TME_LEAVE,
                TRACKMOUSEEVENT,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

use super::{
    display_index, displays, instance, listener::Notice, notification_monitor, position_picker,
    render, startup, ui_font, wide, CHANGED, CHECK_UPDATES, CLOSED_SETTINGS, DISPLAY_CHANGED,
    LANGUAGE_CHANGED, OPEN_SYSTEM_NOTIFICATIONS, POSITION_PICKED, REQUEST_ACCESS, SEND_DEMO,
    TOGGLE_STARTUP, WECHAT_ALERTS_CHANGED,
};
use crate::core::{px, Anchor, Config, Placement, Point, Theme};
use crate::design::{self, Language, Palette, Text};

pub const CLASS: PCWSTR = w!("GMsg.Settings");
pub(super) const PAGE_CLASS: PCWSTR = w!("GMsg.SettingsPage");
const PAGE_HOST: i32 = 140;
const PAGE_TOP: i32 = design::ROW_RECT[1] - design::LIST_PADDING;
const PAGE_HEIGHT: i32 = design::VERSION_RECT[1] - PAGE_TOP;
const TRACK: [u16; 3] = [100, 101, 102];
const VALUE: [u16; 3] = [103, 104, 105];
const SLIDER_LABEL_IDS: [u16; 3] = [141, 142, 143];
const CHOICE_LABEL_IDS: [u16; 5] = [144, 145, 146, 147, 148];
const DENSITY: u16 = 110;
const POSITION: u16 = 111;
const REPOSITION: u16 = 112;
const THEME: u16 = 113;
const LANGUAGE: u16 = 114;
const ACCESS: u16 = 120;
const DEMO: u16 = 121;
const STATUS: u16 = 122;
const STARTUP: u16 = 123;
const UPDATES: u16 = 124;
const SYSTEM_NOTIFICATIONS: u16 = 125;
const WECHAT_ALERTS: u16 = 126;
const DISPLAY: u16 = 127;
const TABS: [u16; 3] = [130, 131, 132];
const TBM_GETPOS: u32 = WM_USER;
const PREVIEW_TIMER: usize = 1;
const MOTION_TIMER: usize = 2;
const LABEL_FADE_MS: u64 = design::UPDATE_FADE_HALF_MS as u64;
const PREVIEW_INTERVAL_MS: u32 = 16;

const THEMES: &[Text] = &[
    design::THEME_SYSTEM,
    design::THEME_LIGHT,
    design::THEME_DARK,
];
const CHOICES: [u16; 5] = [THEME, DENSITY, POSITION, LANGUAGE, DISPLAY];
const CHOICE_LABELS: [Text; 5] = [
    design::THEME_LABEL,
    design::DENSITY_LABEL,
    design::POSITION_LABEL,
    design::LANGUAGE_LABEL,
    design::DISPLAY_LABEL,
];
const LANGUAGES: &[Text] = &[design::CHINESE_LABEL, design::ENGLISH_LABEL];
const DENSITIES: &[Text] = &[design::DOUBLE_LABEL, design::SINGLE_LABEL];
const POSITIONS: &[Text] = &[
    design::BOTTOM_RIGHT,
    design::BOTTOM_LEFT,
    design::TOP_RIGHT,
    design::TOP_LEFT,
    design::CUSTOM_LABEL,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Appearance,
    Special,
}

impl Page {
    const ALL: [Self; 3] = [Self::General, Self::Appearance, Self::Special];
    const LABELS: [Text; 3] = [
        design::GENERAL_LABEL,
        design::APPEARANCE_LABEL,
        design::GMSG_LABEL,
    ];
}

const SLIDER_ROWS: [i32; 3] = [design::WIDTH_ROW, design::DURATION_ROW, design::OPACITY_ROW];
const CHOICE_ROWS: [i32; 5] = [
    design::THEME_ROW,
    design::DENSITY_ROW,
    design::POSITION_ROW,
    design::LANGUAGE_ROW,
    design::DISPLAY_ROW,
];
const SLIDER_LABELS: [Text; 3] = [
    design::WIDTH_LABEL,
    design::DURATION_LABEL,
    design::OPACITY_LABEL,
];
const BUTTON_LABELS: [(u16, Text); 4] = [
    (DEMO, design::SAMPLE_TEST_LABEL),
    (REPOSITION, design::REPOSITION_LABEL),
    (SYSTEM_NOTIFICATIONS, design::SYSTEM_NOTIFICATIONS_ACTION),
    (UPDATES, design::UPDATES_LABEL),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    Preview,
    Connected,
    NeedsConsent,
    Denied,
    Waiting,
    Retry,
}

impl Access {
    pub fn status(self) -> Text {
        match self {
            Self::Preview => design::PREVIEW_STATUS,
            Self::Connected => design::CONNECTED_STATUS,
            Self::NeedsConsent => design::CONSENT_STATUS,
            Self::Denied => design::DENIED_STATUS,
            Self::Waiting => design::WAITING_STATUS,
            Self::Retry => design::RETRY_STATUS,
        }
    }

    fn button(self) -> Option<Text> {
        match self {
            Self::NeedsConsent => Some(design::CONSENT_BUTTON),
            Self::Denied => Some(design::DENIED_BUTTON),
            Self::Retry => Some(design::RETRY_BUTTON),
            _ => None,
        }
    }

    fn indicator(self, current: bool, palette: &Palette) -> u32 {
        if !current {
            return palette.muted;
        }
        match self {
            Self::Connected => palette.success,
            Self::NeedsConsent | Self::Waiting => palette.warning,
            Self::Denied | Self::Retry => palette.error,
            Self::Preview => palette.muted,
        }
    }
}

#[derive(Clone, Copy)]
struct PageMotion {
    started: Instant,
    tab_start: f32,
}

impl PageMotion {
    fn position(self, now: Instant, target: f32) -> Option<f32> {
        let elapsed = now.duration_since(self.started).as_secs_f32() * 1000.0;
        let progress = elapsed / design::PAGE_ANIMATION_MS as f32;
        if progress >= 1.0 {
            return None;
        }

        // Invert the x coordinate of CSS ease-out: cubic-bezier(0, 0, .58, 1).
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..12 {
            let t = (low + high) * 0.5;
            let x = t * t * (1.74 - 0.74 * t);
            if x < progress {
                low = t;
            } else {
                high = t;
            }
        }
        let t = (low + high) * 0.5;
        let eased = t * t * (3.0 - 2.0 * t);
        Some(self.tab_start + (target - self.tab_start) * eased)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum HoverTarget {
    #[default]
    None,
    Row(u8),
    Sample,
}

#[derive(Clone, Copy, Default)]
struct Hover {
    started: Option<NonZeroU32>,
    target: HoverTarget,
}

struct RowColors {
    background: u32,
    text: u32,
    detail: u32,
    field: u32,
    control_text: u32,
}

impl RowColors {
    fn new(palette: &Palette, progress: f32, available: bool) -> Self {
        let fade = |from, to| match progress {
            0.0 => from,
            1.0 => to,
            amount => mix(from, to, amount),
        };
        Self {
            background: fade(palette.list, palette.hover_row),
            text: fade(
                if available {
                    palette.text
                } else {
                    palette.muted
                },
                palette.hover_text,
            ),
            detail: fade(palette.muted, palette.hover_muted),
            field: fade(palette.field, palette.hover_field),
            control_text: fade(palette.control_text, palette.hover_text),
        }
    }
}

struct Panel {
    controller: HWND,
    dpi: Cell<u32>,
    fonts: Cell<[HFONT; 3]>,
    hover: Cell<Hover>,
    tracked_mouse: Cell<HWND>,
    light: Cell<bool>,
    page: Cell<Page>,
    language: Cell<Language>,
    picker: Cell<HWND>,
    custom_offset: Cell<Option<Point>>,
    tab_position: Cell<f32>,
    motion: Cell<Option<PageMotion>>,
    update_started: Cell<Option<u64>>,
    status: Cell<Text>,
    access: Cell<Access>,
    startup: Cell<startup::State>,
    wechat_alerts: Cell<bool>,
    wechat_preview_ready: Cell<bool>,
    display: Cell<u32>,
    config: Cell<Config>,
    dragging: Cell<bool>,
    preview_timer: Cell<bool>,
    pending_preview: Cell<Option<Config>>,
}

pub(super) struct Initial {
    pub controller: HWND,
    pub config: Config,
    pub display: u32,
    pub custom_offset: Option<Point>,
    pub light: bool,
    pub language: Language,
    pub status: Text,
    pub access: Access,
    pub startup: startup::State,
    pub wechat_alerts: bool,
    pub wechat_preview_ready: bool,
}

pub(super) fn show(initial: Initial) -> windows::core::Result<HWND> {
    unsafe {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        let _ = InitCommonControlsEx(&controls);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            super::NAME,
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            design::WINDOW_WIDTH,
            design::WINDOW_HEIGHT,
            None,
            None,
            instance(),
            Some((&initial as *const Initial).cast()),
        )
    }
}

pub(super) unsafe fn export_media(
    directory: &Path,
    canvas: &render::Canvas,
) -> Result<(), Box<dyn std::error::Error>> {
    let defaults = Config::default();
    let panel = show(Initial {
        controller: HWND::default(),
        config: defaults,
        display: design::DEFAULT_DISPLAY as u32,
        custom_offset: None,
        light: false,
        language: Language::Chinese,
        status: design::PREVIEW_STATUS,
        access: Access::Preview,
        startup: startup::State::Unavailable,
        wechat_alerts: false,
        wechat_preview_ready: false,
    })?;
    let export = || -> Result<(), Box<dyn std::error::Error>> {
        let mut frames = std::fs::File::create(directory.join("settings.csv"))?;
        let select = |page: Page| {
            SendMessageW(
                panel,
                WM_COMMAND,
                WPARAM(TABS[page as usize] as usize),
                LPARAM(0),
            );
        };
        render::Bitmap::capture(panel)?.export(&directory.join("settings-general.bgra"))?;
        select(Page::Special);
        render::Bitmap::capture(panel)?.export(&directory.join("settings-special.bgra"))?;
        select(Page::Appearance);
        let mut panel_rect = RECT::default();
        GetWindowRect(panel, &mut panel_rect)?;
        let slider = control(panel, TRACK[0] as i32)?;
        let mut slider_origin = POINT::default();
        ClientToScreen(slider, &mut slider_origin).ok()?;
        let sample = Notice::sample(0, Language::Chinese);
        for width in (defaults.width..=420).step_by(18) {
            SendMessageW(slider, TBM_SETPOS, WPARAM(1), LPARAM(width as isize));
            SendMessageW(
                panel,
                WM_HSCROLL,
                WPARAM(TB_THUMBTRACK as usize),
                LPARAM(slider.0 as isize),
            );
            let mut thumb = RECT::default();
            SendMessageW(
                slider,
                TBM_GETTHUMBRECT,
                WPARAM(0),
                LPARAM((&mut thumb as *mut RECT) as isize),
            );
            writeln!(
                frames,
                "{width},{},{}",
                slider_origin.x - panel_rect.left + (thumb.left + thumb.right) / 2,
                slider_origin.y - panel_rect.top + (thumb.top + thumb.bottom) / 2
            )?;
            render::Bitmap::capture(panel)?
                .export(&directory.join(format!("width-{width}.bgra")))?;
            let config = Config { width, ..defaults };
            let placement = Placement {
                x: 0,
                y: 0,
                width,
                height: config.height(),
            };
            canvas
                .paint(
                    placement,
                    96,
                    render::CardStyle::new(config, false),
                    &sample,
                )?
                .export(&directory.join(format!("preview-{width}.bgra")))?;
        }
        SendMessageW(
            slider,
            TBM_SETPOS,
            WPARAM(1),
            LPARAM(defaults.width as isize),
        );
        SendMessageW(
            panel,
            WM_HSCROLL,
            WPARAM(TB_ENDTRACK as usize),
            LPARAM(slider.0 as isize),
        );
        render::Bitmap::capture(panel)?.export(&directory.join("settings.bgra"))?;

        select(Page::General);
        for (name, id) in [
            ("startup", STARTUP),
            ("system-notifications", SYSTEM_NOTIFICATIONS),
            ("updates", UPDATES),
        ] {
            let mut bounds = RECT::default();
            GetWindowRect(control(panel, id as i32)?, &mut bounds)?;
            writeln!(
                frames,
                "{name},{},{}",
                (bounds.left + bounds.right) / 2 - panel_rect.left,
                (bounds.top + bounds.bottom) / 2 - panel_rect.top
            )?;
        }
        set_status(panel, Access::Connected.status(), Access::Connected);
        set_startup(panel, startup::State::Off);
        render::Bitmap::capture(panel)?.export(&directory.join("settings-connected.bgra"))?;
        set_startup(panel, startup::State::On);
        render::Bitmap::capture(panel)?.export(&directory.join("settings-startup.bgra"))?;
        set_status(panel, design::PREVIEW_STATUS, Access::Preview);
        set_startup(panel, startup::State::Unavailable);

        select(Page::Appearance);
        let density = control(panel, DENSITY as i32)?;
        let mut combo = COMBOBOXINFO {
            cbSize: size_of::<COMBOBOXINFO>() as u32,
            ..Default::default()
        };
        GetComboBoxInfo(density, &mut combo)?;
        let mut button = POINT {
            x: (combo.rcButton.left + combo.rcButton.right) / 2,
            y: (combo.rcButton.top + combo.rcButton.bottom) / 2,
        };
        ClientToScreen(density, &mut button).ok()?;
        writeln!(
            frames,
            "density,{},{}",
            button.x - panel_rect.left,
            button.y - panel_rect.top
        )?;

        let _ = ShowWindow(panel, SW_SHOWNOACTIVATE);
        SendMessageW(density, CB_SHOWDROPDOWN, WPARAM(1), LPARAM(0));
        let mut list = RECT::default();
        GetWindowRect(combo.hwndList, &mut list)?;
        render::Bitmap::capture(combo.hwndList)?.export(&directory.join("density-menu.bgra"))?;
        writeln!(
            frames,
            "menu,{},{}",
            list.left - panel_rect.left,
            list.top - panel_rect.top
        )?;
        SendMessageW(density, CB_SHOWDROPDOWN, WPARAM(0), LPARAM(0));
        SendMessageW(density, CB_SETCURSEL, WPARAM(0), LPARAM(0));
        SendMessageW(
            panel,
            WM_COMMAND,
            WPARAM(DENSITY as usize | ((CBN_SELCHANGE as usize) << 16)),
            LPARAM(density.0 as isize),
        );
        render::Bitmap::capture(panel)?.export(&directory.join("density-double.bgra"))?;
        Ok(())
    };
    let result = export();
    let _ = DestroyWindow(panel);
    result
}

pub fn set_startup(window: HWND, state: startup::State) {
    unsafe {
        let panel = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Panel;
        if let (Some(panel), Ok(button)) = (panel.as_ref(), control(window, STARTUP as i32)) {
            panel.startup.set(state);
            set_text(button, &panel.startup_label());
            let _ = EnableWindow(button, startup_available(state));
            if !startup_available(state)
                && panel.hover.get().target == HoverTarget::Row(design::STARTUP_ROW as u8)
            {
                panel.set_hover(window, HoverTarget::None);
            }
            panel.invalidate_hover(window, HoverTarget::Row(design::STARTUP_ROW as u8));
            let _ = InvalidateRect(button, None, false);
        }
    }
}

fn startup_available(state: startup::State) -> bool {
    !matches!(
        state,
        startup::State::Unavailable | startup::State::Checking
    )
}

pub(super) fn set_wechat_preview_ready(window: HWND, ready: bool) {
    if window.is_invalid() {
        return;
    }
    unsafe {
        let panel = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Panel;
        if let Some(panel) = panel.as_ref() {
            if panel.wechat_preview_ready.replace(ready) != ready {
                panel.update_wechat_label(window);
            }
        }
    }
}

pub fn set_status(window: HWND, status: Text, access: Access) {
    unsafe {
        let panel = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Panel;
        if let Some(panel) = panel.as_ref() {
            panel.status.set(status);
            panel.set_item_text(window, STATUS, status);
            let previous_access = panel.access.replace(access);
            if previous_access != access {
                panel.update_access_button(window);
                if panel.page.get() == Page::General
                    && previous_access.button().is_some() != access.button().is_some()
                {
                    panel.set_hover(window, HoverTarget::None);
                    panel.layout_page(window);
                }
            }
            if let Ok(host) = GetDlgItem(window, PAGE_HOST) {
                let _ = InvalidateRect(host, None, false);
            }
        }
    }
}

pub fn set_appearance(window: HWND, light: bool) {
    if window.is_invalid() {
        return;
    }
    unsafe {
        let pointer = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Panel;
        if let Some(panel) = pointer.as_ref() {
            if panel.light.replace(light) == light {
                return;
            }
            panel.set_title_bar(window);
            let _ = RedrawWindow(window, None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }
}

pub unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let create = &*(lparam.0 as *const CREATESTRUCTW);
        let initial = &*(create.lpCreateParams as *const Initial);
        let panel = Box::new(Panel {
            controller: initial.controller,
            dpi: Cell::new(GetDpiForWindow(hwnd).max(96)),
            fonts: Cell::new([HFONT::default(); 3]),
            hover: Cell::new(Hover::default()),
            tracked_mouse: Cell::new(HWND::default()),
            light: Cell::new(initial.light),
            page: Cell::new(Page::General),
            language: Cell::new(initial.language),
            picker: Cell::new(HWND::default()),
            custom_offset: Cell::new(initial.custom_offset),
            tab_position: Cell::new(0.0),
            motion: Cell::new(None),
            update_started: Cell::new(None),
            status: Cell::new(initial.status),
            access: Cell::new(initial.access),
            startup: Cell::new(initial.startup),
            wechat_alerts: Cell::new(initial.wechat_alerts),
            wechat_preview_ready: Cell::new(initial.wechat_preview_ready),
            display: Cell::new(initial.display),
            config: Cell::new(initial.config),
            dragging: Cell::new(false),
            preview_timer: Cell::new(false),
            pending_preview: Cell::new(None),
        });
        let pointer = Box::into_raw(panel);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, pointer as isize);
        let panel = &*pointer;
        if panel.populate(hwnd).is_err() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(pointer));
            return LRESULT(-1);
        }
        panel.set_title_bar(hwnd);
        panel.layout(hwnd, None);
        return LRESULT(0);
    }

    let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Panel;
    let Some(panel) = pointer.as_ref() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            panel.paint(dc);
            let _ = EndPaint(hwnd, &paint);
        }
        WM_PRINTCLIENT => panel.paint(HDC(wparam.0 as *mut _)),
        WM_DPICHANGED => {
            panel.dpi.set((wparam.0 as u32 & 0xffff).max(96));
            panel.layout(hwnd, (lparam.0 as *const RECT).as_ref());
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX => {
            let child = HWND(lparam.0 as *mut _);
            let dc = HDC(wparam.0 as *mut _);
            let id = GetDlgCtrlID(child) as u16;
            let (background, color) = if msg == WM_CTLCOLORLISTBOX {
                let palette = panel.colors();
                (palette.list, palette.control_text)
            } else {
                let row = panel.control_row_colors(id);
                (
                    row.background,
                    if id == STATUS { row.detail } else { row.text },
                )
            };
            let _ = SetTextColor(dc, rgb(color));
            let _ = SetBkColor(dc, rgb(background));
            let _ = SetDCBrushColor(dc, rgb(background));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        WM_TIMER if wparam.0 == PREVIEW_TIMER => {
            let _ = KillTimer(hwnd, PREVIEW_TIMER);
            panel.preview_timer.set(false);
            if let Some(config) = panel.pending_preview.take() {
                panel.preview(hwnd, config);
            }
        }
        WM_TIMER if wparam.0 == MOTION_TIMER => panel.animate(hwnd),
        WM_DISPLAYCHANGE => {
            if let Ok(combo) = control(hwnd, DISPLAY as i32) {
                panel.set_options(combo, DISPLAY, 0);
            }
        }
        WM_DRAWITEM => {
            let drawing = &*(lparam.0 as *const DRAWITEMSTRUCT);
            panel.draw_item(drawing);
            return LRESULT(1);
        }
        WM_HSCROLL => {
            let source = HWND(lparam.0 as *mut _);
            if !source.is_invalid() && TRACK.contains(&(GetDlgCtrlID(source) as u16)) {
                let event = (wparam.0 & 0xffff) as u32;
                let dragging = event != TB_ENDTRACK
                    && (event == TB_THUMBTRACK
                        || event == TB_THUMBPOSITION
                        || GetCapture() == source);
                panel.changed(hwnd, dragging);
            }
        }
        POSITION_PICKED => {
            if let Ok(combo) = control(hwnd, POSITION as i32) {
                panel.custom_offset.set(Some(Point {
                    x: wparam.0 as i32,
                    y: lparam.0 as i32,
                }));
                SendMessageW(
                    combo,
                    CB_SETCURSEL,
                    WPARAM(Anchor::Custom as usize),
                    LPARAM(0),
                );
                let _ = InvalidateRect(combo, None, false);
                let _ = PostMessageW(panel.controller, POSITION_PICKED, wparam, lparam);
                panel.changed(hwnd, false);
            }
        }
        position_picker::CLOSED if panel.picker.get().0 as usize == wparam.0 => {
            panel.picker.set(HWND::default());
        }
        WM_COMMAND => {
            let id = wparam.0 as u16;
            let event = (wparam.0 >> 16) as u32;
            if event == BN_CLICKED {
                if let Some(index) = TABS.iter().position(|&tab| tab == id) {
                    panel.show_page(hwnd, Page::ALL[index]);
                    return LRESULT(0);
                }
            }
            match id {
                LANGUAGE if event == CBN_SELCHANGE => {
                    let combo = HWND(lparam.0 as *mut _);
                    let selected = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                    if selected >= 0 {
                        panel.change_language(hwnd, Language::from_setting(selected as usize));
                    }
                }
                DISPLAY if matches!(event, CBN_SELCHANGE | CBN_SELENDOK) => {
                    let combo = HWND(lparam.0 as *mut _);
                    if event == CBN_SELENDOK
                        || SendMessageW(combo, CB_GETDROPPEDSTATE, WPARAM(0), LPARAM(0)).0 == 0
                    {
                        panel.change_display(combo);
                    }
                    let _ = InvalidateRect(combo, None, false);
                }
                THEME | DENSITY | POSITION => {
                    if let Ok(combo) = control(hwnd, id as i32) {
                        let _ = InvalidateRect(combo, None, false);
                        if id == POSITION
                            && event == CBN_SELCHANGE
                            && SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0
                                == Anchor::Custom as isize
                        {
                            panel.pick_position(hwnd);
                            return LRESULT(0);
                        }
                    }
                    if event == CBN_SELCHANGE {
                        panel.changed(hwnd, false);
                    }
                }
                REPOSITION if event == BN_CLICKED => panel.pick_position(hwnd),
                ACCESS if event == BN_CLICKED => {
                    let _ = PostMessageW(panel.controller, REQUEST_ACCESS, WPARAM(0), LPARAM(0));
                }
                DEMO if event == BN_CLICKED => {
                    let _ = PostMessageW(panel.controller, SEND_DEMO, WPARAM(0), LPARAM(0));
                }
                WECHAT_ALERTS if event == BN_CLICKED => {
                    if control(hwnd, WECHAT_ALERTS as i32).is_ok() {
                        let enabled = !panel.wechat_alerts.get();
                        if PostMessageW(
                            panel.controller,
                            WECHAT_ALERTS_CHANGED,
                            WPARAM(usize::from(enabled)),
                            LPARAM(0),
                        )
                        .is_ok()
                        {
                            panel.wechat_alerts.set(enabled);
                            panel.update_wechat_label(hwnd);
                        }
                    }
                }
                UPDATES if event == BN_CLICKED => {
                    if panel.update_started.get().is_none() {
                        panel.update_started.set(Some(super::tick()));
                        panel.invalidate_updates(hwnd);
                        if SetTimer(hwnd, MOTION_TIMER, PREVIEW_INTERVAL_MS, None) == 0 {
                            panel.update_started.set(None);
                        }
                        let _ = PostMessageW(panel.controller, CHECK_UPDATES, WPARAM(0), LPARAM(0));
                    }
                }
                STARTUP | SYSTEM_NOTIFICATIONS if event == BN_CLICKED => {
                    let command = match id {
                        STARTUP => TOGGLE_STARTUP,
                        _ => OPEN_SYSTEM_NOTIFICATIONS,
                    };
                    let _ = PostMessageW(panel.controller, command, WPARAM(0), LPARAM(0));
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        WM_CLOSE | WM_SYSCOMMAND if msg == WM_CLOSE || (wparam.0 as u32 & 0xfff0) == SC_CLOSE => {
            // The last coalesced position can still be pending when the panel closes.
            panel.send_change(panel.config.get(), 0);
            let _ = DestroyWindow(hwnd);
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let panel = Box::from_raw(pointer);
            let _ = PostMessageW(
                panel.controller,
                CLOSED_SETTINGS,
                WPARAM(hwnd.0 as usize),
                LPARAM(0),
            );
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

pub(super) unsafe extern "system" fn page_procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Ok(parent) = GetParent(hwnd) {
        match msg {
            WM_COMMAND | WM_HSCROLL | WM_DRAWITEM | WM_MEASUREITEM | WM_CTLCOLORSTATIC
            | WM_CTLCOLORLISTBOX => return SendMessageW(parent, msg, wparam, lparam),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT | WM_PRINTCLIENT => {
                let panel = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const Panel;
                if let Some(panel) = panel.as_ref() {
                    if msg == WM_PAINT {
                        let mut paint = PAINTSTRUCT::default();
                        panel.paint_page(BeginPaint(hwnd, &mut paint));
                        let _ = EndPaint(hwnd, &paint);
                    } else {
                        panel.paint_page(HDC(wparam.0 as *mut _));
                    }
                    return LRESULT(0);
                }
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub(super) unsafe fn pointer_message(window: HWND, message: &MSG) {
    let panel = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Panel;
    let Some(panel) = panel.as_ref() else {
        return;
    };
    let (source, origin, point) = if message.message == WM_MOUSELEAVE {
        if message.hwnd != panel.tracked_mouse.get() {
            return;
        }
        panel.tracked_mouse.set(HWND::default());
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_err() {
            panel.set_hover(window, HoverTarget::None);
            return;
        }
        (WindowFromPoint(point), HWND::default(), point)
    } else {
        let point = POINT {
            x: i32::from(message.lParam.0 as i16),
            y: i32::from((message.lParam.0 >> 16) as i16),
        };
        (message.hwnd, message.hwnd, point)
    };
    let target = panel.hover_target(window, source, origin, point);
    if target != HoverTarget::None && source != panel.tracked_mouse.get() {
        let mut tracking = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: source,
            dwHoverTime: 0,
        };
        if TrackMouseEvent(&mut tracking).is_ok() {
            panel.tracked_mouse.set(source);
        }
    }
    panel.set_hover(window, target);
}

impl Panel {
    unsafe fn hover_target(
        &self,
        window: HWND,
        source: HWND,
        origin: HWND,
        mut point: POINT,
    ) -> HoverTarget {
        if source.is_invalid() {
            return HoverTarget::None;
        }
        if GetDlgCtrlID(source) == DEMO as i32
            && GetParent(source).is_ok_and(|parent| parent == window)
        {
            if origin != source {
                MapWindowPoints(origin, source, std::slice::from_mut(&mut point));
            }
            let mut button = RECT::default();
            if GetClientRect(source, &mut button).is_ok() && PtInRect(&button, point).as_bool() {
                return HoverTarget::Sample;
            }
            return HoverTarget::None;
        }
        let Ok(host) = GetDlgItem(window, PAGE_HOST) else {
            return HoverTarget::None;
        };
        if source != host && !IsChild(host, source).as_bool() {
            return HoverTarget::None;
        }
        if origin != host {
            MapWindowPoints(origin, host, std::slice::from_mut(&mut point));
        }
        point.y += px(PAGE_TOP, self.dpi.get());
        if let HoverTarget::Row(row) = self.hover.get().target {
            let current = i32::from(row);
            if current <= self.last_row()
                && self.row_visible(current)
                && self.row_available(current)
                && PtInRect(&self.row_frame(current), point).as_bool()
            {
                return HoverTarget::Row(row);
            }
        }
        for row in 0..=self.last_row() {
            if self.row_visible(row) && PtInRect(&self.row_frame(row), point).as_bool() {
                return if self.row_available(row) {
                    HoverTarget::Row(row as u8)
                } else {
                    HoverTarget::None
                };
            }
        }
        HoverTarget::None
    }

    unsafe fn set_hover(&self, window: HWND, target: HoverTarget) {
        let previous = self.hover.get().target;
        if target == previous {
            return;
        }
        let mut hover = Hover {
            target,
            started: None,
        };
        if target != HoverTarget::None
            && super::animations_enabled()
            && SetTimer(window, MOTION_TIMER, PREVIEW_INTERVAL_MS, None) != 0
        {
            hover.started = NonZeroU32::new((super::tick() as u32).max(1));
        }
        self.hover.set(hover);
        self.invalidate_hover(window, previous);
        self.invalidate_hover(window, target);
    }

    unsafe fn invalidate_hover(&self, window: HWND, target: HoverTarget) {
        match target {
            HoverTarget::Row(row) => {
                if let Ok(host) = GetDlgItem(window, PAGE_HOST) {
                    let mut bounds = self.row_frame(i32::from(row));
                    let _ = OffsetRect(&mut bounds, 0, -px(PAGE_TOP, self.dpi.get()));
                    let _ =
                        RedrawWindow(host, Some(&bounds), None, RDW_INVALIDATE | RDW_ALLCHILDREN);
                }
            }
            HoverTarget::Sample => {
                if let Ok(button) = GetDlgItem(window, DEMO as i32) {
                    let _ = InvalidateRect(button, None, false);
                }
            }
            HoverTarget::None => {}
        }
    }

    fn hover_progress(&self, target: HoverTarget) -> f32 {
        let hover = self.hover.get();
        if target == HoverTarget::None || hover.target != target {
            return 0.0;
        }
        hover.started.map_or(1.0, |started| {
            let elapsed = (super::tick() as u32).wrapping_sub(started.get());
            elapsed.min(design::HOVER_MS as u32) as f32 / design::HOVER_MS as f32
        })
    }

    fn row_colors(&self, row: i32) -> RowColors {
        let palette = self.colors();
        let row_available = self.row_available(row);
        let progress = if row_available && row >= 0 {
            self.hover_progress(HoverTarget::Row(row as u8))
        } else {
            0.0
        };
        RowColors::new(palette, progress, row_available)
    }

    fn control_row_colors(&self, id: u16) -> RowColors {
        self.row_colors(control_row(id).unwrap_or(-1))
    }
    fn label(&self, text: Text) -> &'static str {
        text.get(self.language.get())
    }

    fn startup_label(&self) -> String {
        self.switch_label(design::STARTUP_LABEL, self.startup.get().label())
    }

    fn wechat_label(&self) -> String {
        self.switch_label(design::WECHAT_ALERTS_LABEL, self.wechat_state())
    }

    fn wechat_state(&self) -> Text {
        let enabled = self.wechat_alerts.get();
        if enabled && !self.wechat_preview_ready.get() {
            design::WECHAT_WAITING
        } else {
            switch_state(enabled)
        }
    }

    unsafe fn update_wechat_label(&self, hwnd: HWND) {
        if let Ok(button) = control(hwnd, WECHAT_ALERTS as i32) {
            set_text(button, &self.wechat_label());
            let _ = InvalidateRect(button, None, false);
        }
    }

    fn switch_label(&self, title: Text, state: Text) -> String {
        format!("{} ({})", self.label(title), self.label(state))
    }

    unsafe fn set_item_text(&self, hwnd: HWND, id: u16, value: Text) {
        if let Ok(item) = control(hwnd, id as i32) {
            set_text(item, self.label(value));
        }
    }

    unsafe fn set_options(&self, combo: HWND, id: u16, selected: usize) {
        SendMessageW(combo, CB_RESETCONTENT, WPARAM(0), LPARAM(0));
        if id == DISPLAY {
            let displays = displays();
            for display in &displays {
                let index = add_option(combo, &self.display_label(display.number));
                if index >= 0 {
                    SendMessageW(
                        combo,
                        CB_SETITEMDATA,
                        WPARAM(index as usize),
                        LPARAM(display.number as isize),
                    );
                }
            }
            if let Some(index) = display_index(&displays, self.display.get()) {
                SendMessageW(combo, CB_SETCURSEL, WPARAM(index), LPARAM(0));
            }
            return;
        }
        for &option in options(id) {
            add_option(combo, self.label(option));
        }
        SendMessageW(combo, CB_SETCURSEL, WPARAM(selected), LPARAM(0));
    }

    fn display_label(&self, number: u32) -> String {
        format!("{} {number}", self.label(design::DISPLAY_NAME))
    }

    unsafe fn change_display(&self, combo: HWND) {
        let selected = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        if selected < 0 {
            return;
        }
        let number = SendMessageW(combo, CB_GETITEMDATA, WPARAM(selected as usize), LPARAM(0)).0;
        if number > 0 && number as u32 != self.display.get() {
            if PostMessageW(
                self.controller,
                DISPLAY_CHANGED,
                WPARAM(number as usize),
                LPARAM(0),
            )
            .is_ok()
            {
                self.display.set(number as u32);
            }
        }
    }

    unsafe fn change_language(&self, hwnd: HWND, language: Language) {
        if self.language.replace(language) == language {
            return;
        }
        for (id, label) in TABS.into_iter().zip(Page::LABELS).chain(BUTTON_LABELS) {
            self.set_item_text(hwnd, id, label);
        }
        for (index, label) in SLIDER_LABELS.into_iter().enumerate() {
            self.set_item_text(hwnd, SLIDER_LABEL_IDS[index], label);
            self.set_item_text(hwnd, TRACK[index], label);
        }
        for (index, id) in CHOICES.into_iter().enumerate() {
            self.set_item_text(hwnd, CHOICE_LABEL_IDS[index], CHOICE_LABELS[index]);
            if let Ok(combo) = control(hwnd, id as i32) {
                let selected = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                self.set_options(combo, id, selected.max(0) as usize);
            }
        }
        if let Ok(startup) = control(hwnd, STARTUP as i32) {
            set_text(startup, &self.startup_label());
        }
        if let Ok(wechat) = control(hwnd, WECHAT_ALERTS as i32) {
            set_text(wechat, &self.wechat_label());
        }
        self.set_item_text(hwnd, STATUS, self.status.get());
        self.update_access_button(hwnd);
        self.values(hwnd, self.config.get(), None);
        let _ = RedrawWindow(hwnd, None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
        let _ = PostMessageW(
            self.controller,
            LANGUAGE_CHANGED,
            WPARAM(language as usize),
            LPARAM(0),
        );
    }

    fn colors(&self) -> &'static Palette {
        design::palette(self.light.get())
    }

    unsafe fn set_title_bar(&self, hwnd: HWND) {
        let palette = self.colors();
        let dark = i32::from(!self.light.get());
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast(),
            size_of::<i32>() as u32,
        );
        for (attribute, color) in [
            (DWMWA_CAPTION_COLOR, palette.background),
            (DWMWA_TEXT_COLOR, palette.tab_text),
            (DWMWA_BORDER_COLOR, palette.background),
        ] {
            let value = rgb(color);
            let _ = DwmSetWindowAttribute(
                hwnd,
                attribute,
                (&value as *const COLORREF).cast(),
                size_of::<COLORREF>() as u32,
            );
        }
    }

    unsafe fn populate(&self, hwnd: HWND) -> windows::core::Result<()> {
        let button = WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
        self.create_button(hwnd, DEMO, button)?;
        for (id, label) in TABS.into_iter().zip(Page::LABELS) {
            child(hwnd, w!("BUTTON"), self.label(label), button, id)?;
        }
        let host = self.create_page(hwnd, Page::General)?;
        self.attach_page(hwnd, host, Page::General);
        Ok(())
    }

    unsafe fn create_page(&self, hwnd: HWND, page: Page) -> windows::core::Result<HWND> {
        let host = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            PAGE_CLASS,
            None,
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            hwnd,
            None,
            instance(),
            None,
        )?;
        if let Err(error) = self.populate_page(host, page) {
            let _ = DestroyWindow(host);
            return Err(error);
        }
        Ok(host)
    }

    unsafe fn attach_page(&self, hwnd: HWND, host: HWND, page: Page) {
        SetWindowLongPtrW(host, GWLP_ID, PAGE_HOST as isize);
        self.page.set(page);
        self.values(hwnd, self.config.get(), None);
        self.update_access_button(hwnd);
        self.update_reposition_button(hwnd);
    }

    unsafe fn populate_page(&self, host: HWND, page: Page) -> windows::core::Result<()> {
        let config = self.config.get();
        let button = WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
        match page {
            Page::General => {
                self.create_choice(host, 3, self.language.get() as usize)?;
                self.create_choice(host, 4, 0)?;
                child(
                    host,
                    w!("STATIC"),
                    self.label(self.status.get()),
                    WINDOW_STYLE(SS_CENTERIMAGE.0),
                    STATUS,
                )?;
                self.create_button(host, SYSTEM_NOTIFICATIONS, button)?;
                child(host, w!("BUTTON"), "", button, ACCESS)?;
                let startup = child(host, w!("BUTTON"), &self.startup_label(), button, STARTUP)?;
                let _ = EnableWindow(startup, startup_available(self.startup.get()));
                self.create_button(host, UPDATES, button)?;
            }
            Page::Appearance => {
                self.create_slider(host, 0, design::MIN_WIDTH, design::MAX_WIDTH, config.width)?;
                self.create_slider(
                    host,
                    2,
                    design::MIN_OPACITY,
                    design::MAX_OPACITY,
                    config.opacity,
                )?;
                self.create_slider(
                    host,
                    1,
                    design::MIN_DURATION,
                    design::MAX_DURATION,
                    config.duration_tenths,
                )?;
                self.create_choice(host, 0, config.theme as usize)?;
                self.create_choice(host, 1, usize::from(config.single))?;
                self.create_choice(host, 2, config.anchor as usize)?;
                self.create_button(host, REPOSITION, button)?;
            }
            Page::Special => {
                child(
                    host,
                    w!("BUTTON"),
                    &self.wechat_label(),
                    button,
                    WECHAT_ALERTS,
                )?;
            }
        }
        Ok(())
    }

    unsafe fn create_button(
        &self,
        host: HWND,
        id: u16,
        style: WINDOW_STYLE,
    ) -> windows::core::Result<()> {
        let label = match id {
            DEMO => design::SAMPLE_TEST_LABEL,
            REPOSITION => design::REPOSITION_LABEL,
            SYSTEM_NOTIFICATIONS => design::SYSTEM_NOTIFICATIONS_ACTION,
            _ => design::UPDATES_LABEL,
        };
        child(host, w!("BUTTON"), self.label(label), style, id)?;
        Ok(())
    }

    unsafe fn create_slider(
        &self,
        host: HWND,
        index: usize,
        min: i32,
        max: i32,
        value: i32,
    ) -> windows::core::Result<()> {
        let title = self.label(SLIDER_LABELS[index]);
        child(
            host,
            w!("STATIC"),
            title,
            WINDOW_STYLE(SS_CENTERIMAGE.0),
            SLIDER_LABEL_IDS[index],
        )?;
        let track = child(
            host,
            TRACKBAR_CLASSW,
            title,
            WS_TABSTOP | WINDOW_STYLE(TBS_NOTICKS),
            TRACK[index],
        )?;
        SendMessageW(track, TBM_SETRANGEMIN, WPARAM(0), LPARAM(min as isize));
        SendMessageW(track, TBM_SETRANGEMAX, WPARAM(0), LPARAM(max as isize));
        SendMessageW(track, TBM_SETLINESIZE, WPARAM(0), LPARAM(1));
        SendMessageW(track, TBM_SETPAGESIZE, WPARAM(0), LPARAM(5));
        SendMessageW(track, TBM_SETPOS, WPARAM(1), LPARAM(value as isize));
        let _ = SetWindowSubclass(track, Some(slider_proc), 1, 0);
        child(
            host,
            w!("STATIC"),
            "",
            WINDOW_STYLE(SS_OWNERDRAW.0),
            VALUE[index],
        )?;
        Ok(())
    }

    unsafe fn create_choice(
        &self,
        host: HWND,
        index: usize,
        selected: usize,
    ) -> windows::core::Result<()> {
        let id = CHOICES[index];
        child(
            host,
            w!("STATIC"),
            self.label(CHOICE_LABELS[index]),
            WINDOW_STYLE(SS_CENTERIMAGE.0),
            CHOICE_LABEL_IDS[index],
        )?;
        let style = WS_TABSTOP
            | WS_VSCROLL
            | WINDOW_STYLE((CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32);
        let combo = child(host, w!("COMBOBOX"), "", style, id)?;
        self.set_options(combo, id, selected);
        let _ = SetWindowSubclass(combo, Some(combo_proc), 1, 0);
        Ok(())
    }

    unsafe fn show_page(&self, hwnd: HWND, page: Page) {
        let old_page = self.page.get();
        if old_page == page {
            return;
        }
        let now = Instant::now();
        let old_target = old_page as usize as f32;
        let tab_start = self.motion.get().map_or(self.tab_position.get(), |motion| {
            motion.position(now, old_target).unwrap_or(old_target)
        });
        let Ok(old_host) = GetDlgItem(hwnd, PAGE_HOST) else {
            return;
        };
        let Ok(host) = self.create_page(hwnd, page) else {
            return;
        };
        if IsChild(old_host, GetFocus()).as_bool() {
            if let Ok(tab) = control(hwnd, TABS[page as usize] as i32) {
                let _ = SetFocus(tab);
            }
        }
        if self.dragging.replace(false) {
            let _ = KillTimer(hwnd, PREVIEW_TIMER);
            self.preview_timer.set(false);
            self.pending_preview.set(None);
            self.send_change(self.config.get(), 2);
        }
        self.update_started.set(None);
        self.set_hover(hwnd, HoverTarget::None);
        SetWindowLongPtrW(old_host, GWLP_ID, 0);
        let mut fonts = self.fonts.get();
        let old_page_font = std::mem::replace(&mut fonts[1], self.page_font(page));
        self.fonts.set(fonts);
        self.attach_page(hwnd, host, page);
        self.layout_page(hwnd);
        // Swap the prepared pages in one layout operation and let Win32 dispatch paint normally.
        if swap_pages(old_host, host).is_err() {
            let _ = ShowWindow(host, SW_SHOWNA);
            let _ = ShowWindow(old_host, SW_HIDE);
        }
        let _ = DestroyWindow(old_host);
        let _ = DeleteObject(old_page_font);
        if !self.controller.is_invalid()
            && IsWindowVisible(hwnd).as_bool()
            && super::animations_enabled()
        {
            self.motion.set(Some(PageMotion {
                started: now,
                tab_start,
            }));
            self.tab_position.set(tab_start);
            if SetTimer(hwnd, MOTION_TIMER, USER_TIMER_MINIMUM, None) == 0 {
                self.finish_motion();
            }
        } else {
            self.finish_motion();
        }
        self.invalidate_tabs(hwnd);
    }

    fn finish_motion(&self) {
        self.motion.set(None);
        self.tab_position.set(self.page.get() as usize as f32);
    }

    unsafe fn invalidate_tabs(&self, hwnd: HWND) {
        let _ = RedrawWindow(
            hwnd,
            Some(&self.tabs_bounds()),
            None,
            RDW_INVALIDATE | RDW_ALLCHILDREN,
        );
    }

    unsafe fn invalidate_updates(&self, hwnd: HWND) {
        if let Ok(button) = control(hwnd, UPDATES as i32) {
            let _ = InvalidateRect(button, None, false);
        }
    }

    fn update_feedback(&self) -> (Text, f32) {
        let Some(started) = self.update_started.get() else {
            return (design::UPDATES_LABEL, 1.0);
        };
        let elapsed = super::tick().saturating_sub(started);
        let reset_at = design::UPDATE_FEEDBACK_MS as u64;
        if !super::animations_enabled() {
            return (
                if elapsed < reset_at {
                    design::UPDATES_OPENING
                } else {
                    design::UPDATES_LABEL
                },
                1.0,
            );
        }
        let opening = elapsed >= LABEL_FADE_MS && elapsed < reset_at;
        let opacity = elapsed
            .abs_diff(LABEL_FADE_MS)
            .min(elapsed.abs_diff(reset_at));
        let label = if opening {
            design::UPDATES_OPENING
        } else {
            design::UPDATES_LABEL
        };
        (
            label,
            opacity.min(LABEL_FADE_MS) as f32 / LABEL_FADE_MS as f32,
        )
    }

    unsafe fn animate(&self, hwnd: HWND) {
        let now = super::tick();
        if let Some(motion) = self.motion.get() {
            let target = self.page.get() as usize as f32;
            if let Some(position) = motion.position(Instant::now(), target) {
                self.tab_position.set(position);
            } else {
                self.finish_motion();
            }
            self.invalidate_tabs(hwnd);
        }
        if let Some(started) = self.update_started.get() {
            if now.saturating_sub(started) >= design::UPDATE_FEEDBACK_MS as u64 + LABEL_FADE_MS {
                self.update_started.set(None);
            }
            self.invalidate_updates(hwnd);
        }
        let mut hover = self.hover.get();
        if hover.started.is_some() {
            if self.hover_progress(hover.target) >= 1.0 {
                hover.started = None;
                self.hover.set(hover);
            }
            self.invalidate_hover(hwnd, hover.target);
        }
        if self.motion.get().is_none()
            && self.update_started.get().is_none()
            && hover.started.is_none()
        {
            let _ = KillTimer(hwnd, MOTION_TIMER);
        }
    }

    unsafe fn update_access_button(&self, hwnd: HWND) {
        let Ok(button) = control(hwnd, ACCESS as i32) else {
            return;
        };
        if let Some(label) = self.access.get().button() {
            set_text(button, self.label(label));
            if self.page.get() == Page::General {
                let _ = ShowWindow(button, SW_SHOWNA);
                let _ = InvalidateRect(button, None, false);
                return;
            }
        }
        if self.page.get() == Page::General && GetFocus() == button {
            if let Ok(system) = control(hwnd, SYSTEM_NOTIFICATIONS as i32) {
                let _ = SetFocus(system);
            }
        }
        let _ = ShowWindow(button, SW_HIDE);
    }

    unsafe fn update_reposition_button(&self, hwnd: HWND) {
        if let Ok(button) = control(hwnd, REPOSITION as i32) {
            let show = self.config.get().anchor == Anchor::Custom;
            let _ = ShowWindow(button, if show { SW_SHOWNA } else { SW_HIDE });
            if let Ok(host) = GetParent(button) {
                let _ = InvalidateRect(host, None, false);
            }
        }
    }

    unsafe fn pick_position(&self, hwnd: HWND) {
        // Commit the dropdown selection only after a desktop click, so Esc preserves it.
        if let Ok(combo) = control(hwnd, POSITION as i32) {
            SendMessageW(
                combo,
                CB_SETCURSEL,
                WPARAM(self.config.get().anchor as usize),
                LPARAM(0),
            );
            let _ = InvalidateRect(combo, None, false);
        }
        if IsWindow(self.picker.get()).as_bool() {
            let _ = SetForegroundWindow(self.picker.get());
        } else if let Ok(picker) = position_picker::show(
            hwnd,
            self.config.get(),
            notification_monitor(self.display.get()),
            self.custom_offset.get(),
            self.light.get(),
            self.language.get(),
        ) {
            self.picker.set(picker);
        }
    }

    fn area(&self, x: i32, y: i32, width: i32, height: i32) -> RECT {
        rect(
            px(x, self.dpi.get()),
            px(y, self.dpi.get()),
            px(x + width, self.dpi.get()),
            px(y + height, self.dpi.get()),
        )
    }

    fn design_area(&self, [x, y, width, height]: [i32; 4]) -> RECT {
        self.area(x, y, width, height)
    }

    unsafe fn page_font(&self, page: Page) -> HFONT {
        let dpi = self.dpi.get();
        match page {
            Page::General => HFONT::default(),
            Page::Appearance => ui_font(design::VALUE_FONT, dpi, 600, design::UI_DISPLAY_FACE),
            Page::Special => ui_font(design::WECHAT_LABEL_FONT, dpi, 400, design::UI_TEXT_FACE),
        }
    }

    unsafe fn layout(&self, hwnd: HWND, suggested: Option<&RECT>) {
        let dpi = self.dpi.get();
        let fonts = [
            ui_font(design::SETTINGS_FONT, dpi, 400, design::UI_TEXT_FACE),
            self.page_font(self.page.get()),
            ui_font(design::HEADING_FONT, dpi, 600, design::UI_DISPLAY_FACE),
        ];
        let old_fonts = self.fonts.replace(fonts);
        let item = |id| control(hwnd, id as i32).unwrap_or_default();
        place_control(
            item(DEMO),
            self.design_area(design::SAMPLE_TEST_RECT),
            fonts[0],
            true,
        );
        let [x, y, width, height] = design::TAB_RECT;
        for (index, id) in TABS.into_iter().enumerate() {
            place_control(
                item(id),
                self.area(x + index as i32 * design::TAB_STEP, y, width, height),
                fonts[0],
                true,
            );
        }
        if let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) {
            self.finish_motion();
            self.layout_page(hwnd);
            let _ = ShowWindow(host, SW_SHOWNA);
        }

        for old in old_fonts {
            let _ = DeleteObject(old);
        }
        let mut area = self.area(0, 0, design::WINDOW_WIDTH, design::WINDOW_HEIGHT);
        let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
        let _ = AdjustWindowRectExForDpi(
            &mut area,
            style,
            false,
            WINDOW_EX_STYLE::default(),
            self.dpi.get(),
        );
        let (x, y, flags) = match suggested {
            Some(bounds) => (bounds.left, bounds.top, SWP_NOZORDER | SWP_NOACTIVATE),
            None => (0, 0, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE),
        };
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            area.right - area.left,
            area.bottom - area.top,
            flags,
        );
        let _ = InvalidateRect(hwnd, None, false);
    }

    unsafe fn layout_page(&self, hwnd: HWND) {
        let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) else {
            return;
        };
        let repaint = IsWindowVisible(host).as_bool();
        let fonts = self.fonts.get();
        let scale = |value| px(value, self.dpi.get());
        let page_bounds = self.area(0, PAGE_TOP, design::WINDOW_WIDTH, PAGE_HEIGHT);
        let _ = MoveWindow(
            host,
            page_bounds.left,
            page_bounds.top,
            page_bounds.right - page_bounds.left,
            page_bounds.bottom - page_bounds.top,
            repaint,
        );
        let item = |id| GetDlgItem(host, id as i32).unwrap_or_default();
        let place = |control, mut bounds: RECT, font| {
            bounds.top -= page_bounds.top;
            bounds.bottom -= page_bounds.top;
            place_control(control, bounds, font, repaint);
        };
        if self.page.get() == Page::Appearance {
            for (index, row) in SLIDER_ROWS.into_iter().enumerate() {
                place(
                    item(SLIDER_LABEL_IDS[index]),
                    self.row_area(row, design::ROW_LABEL_RECT),
                    fonts[0],
                );
                place(
                    item(VALUE[index]),
                    self.row_area(row, design::ROW_VALUE_RECT),
                    fonts[1],
                );
                place(
                    item(TRACK[index]),
                    self.row_area(row, design::ROW_CONTROL_RECT),
                    fonts[0],
                );
            }
        }
        for (index, id) in CHOICES.into_iter().enumerate() {
            if choice_page(id) != self.page.get() {
                continue;
            }
            let row = CHOICE_ROWS[index];
            place(
                item(CHOICE_LABEL_IDS[index]),
                self.row_area(row, design::ROW_LABEL_RECT),
                fonts[0],
            );
            let combo = item(id);
            let mut combo_bounds = design::ROW_CONTROL_RECT;
            let item_height = combo_bounds[3] - 4;
            SendMessageW(
                combo,
                CB_SETITEMHEIGHT,
                WPARAM(usize::MAX),
                LPARAM(scale(item_height) as isize),
            );
            SendMessageW(
                combo,
                CB_SETITEMHEIGHT,
                WPARAM(0),
                LPARAM(scale(item_height + 1) as isize),
            );
            combo_bounds[3] = 224;
            place(combo, self.row_area(row, combo_bounds), fonts[0]);
            let mut frame = RECT::default();
            if GetWindowRect(combo, &mut frame).is_ok() {
                // CB_SETITEMHEIGHT sets the selection height inside the native frame.
                let button = self.row_area(row, design::ROW_CONTROL_RECT);
                let frame_padding = frame.bottom - frame.top - scale(item_height);
                let selection_height = (button.bottom - button.top - frame_padding).max(1);
                SendMessageW(
                    combo,
                    CB_SETITEMHEIGHT,
                    WPARAM(usize::MAX),
                    LPARAM(selection_height as isize),
                );
            }
        }
        for (id, row) in [
            (WECHAT_ALERTS, design::WECHAT_ROW),
            (REPOSITION, design::REPOSITION_ROW),
            (ACCESS, design::ACCESS_ROW),
            (STARTUP, design::STARTUP_ROW),
            (SYSTEM_NOTIFICATIONS, design::STATUS_ROW),
            (UPDATES, design::UPDATES_ROW),
        ] {
            if let Ok(control) = GetDlgItem(host, id as i32) {
                place(
                    control,
                    self.row_area(row, design::ROW_CONTROL_RECT),
                    fonts[0],
                );
            }
        }
        if let Ok(status) = GetDlgItem(host, STATUS as i32) {
            place(
                status,
                self.row_area(design::STATUS_ROW, design::STATUS_RECT),
                fonts[0],
            );
        }
    }

    fn row_area(&self, row: i32, [x, y, width, height]: [i32; 4]) -> RECT {
        let [left, top, _, row_height] = design::ROW_RECT;
        let skip_access = self.page.get() == Page::General
            && row >= design::STARTUP_ROW
            && self.access.get().button().is_none();
        let position = row - i32::from(skip_access);
        self.area(
            left + x,
            top + position * (row_height + design::ROW_GAP) + y,
            width,
            height,
        )
    }

    fn row_frame(&self, row: i32) -> RECT {
        let [_, _, width, height] = design::ROW_RECT;
        self.row_area(row, [0, 0, width, height])
    }

    fn last_row(&self) -> i32 {
        match self.page.get() {
            Page::General => design::UPDATES_ROW,
            Page::Appearance if self.config.get().anchor == Anchor::Custom => {
                design::REPOSITION_ROW
            }
            Page::Appearance => design::POSITION_ROW,
            Page::Special => design::WECHAT_ROW,
        }
    }

    fn row_visible(&self, row: i32) -> bool {
        self.page.get() != Page::General
            || row != design::ACCESS_ROW
            || self.access.get().button().is_some()
    }

    fn row_available(&self, row: i32) -> bool {
        self.page.get() != Page::General
            || row != design::STARTUP_ROW
            || startup_available(self.startup.get())
    }

    unsafe fn paint(&self, dc: HDC) {
        let palette = self.colors();
        let scale = |value| px(value, self.dpi.get());
        fill(
            dc,
            self.area(0, 0, design::WINDOW_WIDTH, design::WINDOW_HEIGHT),
            0,
            palette.background,
        );
        fill(
            dc,
            self.design_area(design::HEADING_ICON_RECT),
            scale(25),
            palette.brand_fill,
        );
        fill(dc, self.area(34, 35, 22, 17), scale(5), palette.blue);
        fill(dc, self.area(39, 39, 12, 2), scale(2), 0xffffff);
        fill(dc, self.area(39, 45, 8, 2), scale(2), 0xffffff);
        text(
            dc,
            self.fonts.get()[2],
            self.label(design::HEADING),
            self.design_area(design::HEADING_RECT),
            palette.tab_text,
            DT_LEFT,
        );
        self.paint_tabs(dc);
        text(
            dc,
            self.fonts.get()[0],
            concat!("v", env!("CARGO_PKG_VERSION")),
            self.design_area(design::VERSION_RECT),
            palette.tertiary,
            DT_RIGHT,
        );
    }

    fn tabs_bounds(&self) -> RECT {
        let [x, y, width, height] = design::TAB_RECT;
        self.area(x, y, width + 2 * design::TAB_STEP, height)
    }

    unsafe fn paint_tabs(&self, dc: HDC) {
        let palette = self.colors();
        let [x, y, width, height] = design::TAB_RECT;
        let dpi = self.dpi.get();
        let inset = design::TAB_INSET;
        fill(dc, self.tabs_bounds(), 0, palette.background);
        fill(
            dc,
            self.tabs_bounds(),
            px(2 * design::ROW_RADIUS, dpi),
            palette.tab_track,
        );
        let mut pill = self.area(x + inset, y + inset, width - 2 * inset, height - 2 * inset);
        let left_dip = (x + inset) as f32 + self.tab_position.get() * design::TAB_STEP as f32;
        let left = (left_dip * dpi as f32 / 96.0).round() as i32;
        let offset = left - pill.left;
        let _ = OffsetRect(&mut pill, offset, 0);
        fill(
            dc,
            pill,
            px(2 * (design::ROW_RADIUS - inset), dpi),
            palette.selection,
        );
    }

    unsafe fn paint_page(&self, dc: HDC) {
        let dpi = self.dpi.get();
        let saved = SaveDC(dc);
        let _ = OffsetViewportOrgEx(dc, 0, -px(PAGE_TOP, dpi), None);
        let palette = self.colors();
        let scale = |value| px(value, dpi);
        fill(
            dc,
            self.area(0, PAGE_TOP, design::WINDOW_WIDTH, PAGE_HEIGHT),
            0,
            palette.background,
        );
        let mut list = self.row_frame(0);
        list.bottom = self.row_frame(self.last_row()).bottom;
        let padding = scale(design::LIST_PADDING);
        let _ = InflateRect(&mut list, padding, padding);
        fill(
            dc,
            list,
            scale(2 * (design::ROW_RADIUS + design::LIST_PADDING)),
            palette.list,
        );
        if let HoverTarget::Row(row) = self.hover.get().target {
            let row = i32::from(row);
            if row <= self.last_row() && self.row_visible(row) {
                fill(
                    dc,
                    self.row_frame(row),
                    scale(2 * design::ROW_RADIUS),
                    self.row_colors(row).background,
                );
            }
        }
        let custom_position = self.config.get().anchor == Anchor::Custom;
        let labels: &[(i32, Text)] = match self.page.get() {
            Page::General => &[
                (design::STARTUP_ROW, design::STARTUP_LABEL),
                (design::UPDATES_ROW, design::UPDATES_TITLE),
            ],
            Page::Appearance if custom_position => {
                &[(design::REPOSITION_ROW, design::REPOSITION_TITLE)]
            }
            Page::Appearance | Page::Special => &[],
        };
        let font = self.fonts.get()[0];
        for &(row, label) in labels {
            text(
                dc,
                font,
                self.label(label),
                self.row_area(row, design::ROW_LABEL_RECT),
                self.row_colors(row).text,
                DT_LEFT,
            );
        }
        if self.page.get() == Page::General {
            if self.row_visible(design::ACCESS_ROW) {
                text(
                    dc,
                    font,
                    self.label(design::ACCESS_LABEL),
                    self.row_area(design::ACCESS_ROW, design::ROW_LABEL_RECT),
                    self.row_colors(design::ACCESS_ROW).text,
                    DT_LEFT,
                );
            }
            let row = design::STATUS_ROW;
            text(
                dc,
                font,
                self.label(design::NOTIFICATION_SECTION_LABEL),
                self.row_area(row, design::STATUS_TITLE_RECT),
                self.row_colors(row).text,
                DT_LEFT,
            );
            fill(
                dc,
                self.row_area(row, design::STATUS_DOT_RECT),
                scale(7),
                self.access
                    .get()
                    .indicator(self.status.get() == self.access.get().status(), palette),
            );
        } else if self.page.get() == Page::Special {
            let row = design::WECHAT_ROW;
            text(
                dc,
                self.fonts.get()[1],
                self.label(design::WECHAT_ALERTS_LABEL),
                self.row_area(row, design::ROW_LABEL_RECT),
                self.row_colors(row).text,
                DT_LEFT,
            );
        }
        let _ = RestoreDC(dc, saved);
    }

    unsafe fn draw_switch(
        &self,
        drawing: &DRAWITEMSTRUCT,
        focused: bool,
        enabled: bool,
        status: Text,
    ) {
        let palette = self.colors();
        let dc = drawing.hDC;
        let bounds = drawing.rcItem;
        let dpi = self.dpi.get();
        let sx = |value| px(value, dpi);
        let middle = bounds.bottom / 2;
        let pressed = drawing.itemState.0 & ODS_SELECTED.0 != 0;
        let row = self.control_row_colors(drawing.CtlID as u16);
        let disabled = drawing.itemState.0 & ODS_DISABLED.0 != 0;
        let opacity = if disabled { 0.58 } else { 1.0 };
        let face = if pressed { palette.pressed } else { row.field };
        let color = |foreground| {
            if disabled {
                mix(row.background, foreground, opacity)
            } else {
                foreground
            }
        };
        fill(dc, bounds, 0, row.background);
        fill(dc, bounds, sx(16), color(face));
        if focused {
            draw_focus(dc, bounds, dpi);
        }
        let font = self.fonts.get()[0];
        let label = self.label(status);
        let caption = wide(label);
        let mut extent = SIZE::default();
        let previous = SelectObject(dc, font);
        let _ = GetTextExtentPoint32W(dc, &caption[..caption.len() - 1], &mut extent);
        SelectObject(dc, previous);
        let track = if enabled {
            palette.switch_on
        } else {
            palette.switch_off
        };
        let left = (bounds.left + bounds.right - sx(40) - extent.cx) / 2;
        let right = left + sx(32);
        let knob = sx(6);
        let center = if enabled { right - sx(8) } else { left + sx(8) };
        fill(
            dc,
            rect(left, middle - sx(8), right, middle + sx(8)),
            sx(16),
            color(track),
        );
        fill(
            dc,
            rect(center - knob, middle - knob, center + knob, middle + knob),
            knob * 2,
            color(0xffffff),
        );
        let mut status_bounds = bounds;
        status_bounds.left = right + sx(8);
        text(
            dc,
            font,
            label,
            status_bounds,
            if disabled {
                color(palette.muted)
            } else {
                row.control_text
            },
            DT_LEFT,
        );
    }

    unsafe fn draw_item(&self, drawing: &DRAWITEMSTRUCT) {
        let palette = self.colors();
        let dc = drawing.hDC;
        let bounds = drawing.rcItem;
        let focused = drawing.itemState.0 & ODS_FOCUS.0 != 0;
        let pressed = drawing.itemState.0 & ODS_SELECTED.0 != 0;
        let dpi = self.dpi.get();
        if let Some(index) = TABS.iter().position(|&tab| tab == drawing.CtlID as u16) {
            let selected = self.page.get() == Page::ALL[index];
            let [x, y, _, _] = design::TAB_RECT;
            let saved = SaveDC(dc);
            IntersectClipRect(dc, bounds.left, bounds.top, bounds.right, bounds.bottom);
            let _ = OffsetViewportOrgEx(
                dc,
                -px(x + index as i32 * design::TAB_STEP, dpi),
                -px(y, dpi),
                None,
            );
            self.paint_tabs(dc);
            let _ = RestoreDC(dc, saved);
            text(
                dc,
                self.fonts.get()[0],
                self.label(Page::LABELS[index]),
                bounds,
                if selected {
                    palette.tab_text
                } else {
                    palette.tab_muted
                },
                DT_CENTER,
            );
            if focused {
                let mut focus = bounds;
                let inset = px(4, dpi);
                let _ = InflateRect(&mut focus, -inset, -inset);
                let _ = DrawFocusRect(dc, &focus);
            }
            return;
        }
        let id = drawing.CtlID as u16;
        let row = self.control_row_colors(id);
        if let Some(index) = VALUE.iter().position(|&value| value == id) {
            fill(dc, bounds, 0, row.background);
            tabular_text(
                dc,
                self.fonts.get()[1],
                &self.format_value(index, slider_values(self.config.get())[index]),
                bounds,
                row.text,
            );
            return;
        }
        match id {
            STARTUP => {
                let state = self.startup.get();
                self.draw_switch(drawing, focused, state == startup::State::On, state.label());
            }
            WECHAT_ALERTS => {
                let enabled = self.wechat_alerts.get();
                self.draw_switch(drawing, focused, enabled, self.wechat_state());
            }
            DEMO => {
                let scale = |value| px(value, dpi);
                fill(dc, bounds, 0, palette.background);
                fill(
                    dc,
                    bounds,
                    scale(2 * design::ROW_RADIUS),
                    if pressed {
                        palette.brand_hover
                    } else {
                        mix(
                            palette.brand_fill,
                            palette.brand_hover,
                            self.hover_progress(HoverTarget::Sample),
                        )
                    },
                );
                let mut label = bounds;
                label.right -= scale(22);
                text(
                    dc,
                    self.fonts.get()[0],
                    self.label(design::SAMPLE_TEST_LABEL),
                    label,
                    palette.blue,
                    DT_RIGHT,
                );
                let x = bounds.right - scale(16);
                let y = bounds.top + scale(6);
                let point = |dx, dy| POINT {
                    x: x + scale(dx),
                    y: y + scale(dy),
                };
                let old_color = SetDCPenColor(dc, rgb(palette.blue));
                let old_pen = SelectObject(dc, GetStockObject(DC_PEN));
                let _ = Polyline(dc, &[point(2, 10), point(10, 2)]);
                let _ = Polyline(dc, &[point(5, 2), point(10, 2), point(10, 7)]);
                SelectObject(dc, old_pen);
                let _ = SetDCPenColor(dc, old_color);
                if focused {
                    draw_focus(dc, bounds, dpi);
                }
            }
            ACCESS | UPDATES | SYSTEM_NOTIFICATIONS | REPOSITION => {
                fill(dc, bounds, 0, row.background);
                let (update_label, update_opacity) = if id == UPDATES {
                    self.update_feedback()
                } else {
                    (design::UPDATES_LABEL, 1.0)
                };
                let label = match id {
                    REPOSITION => Some(design::REPOSITION_LABEL),
                    SYSTEM_NOTIFICATIONS => Some(design::SYSTEM_NOTIFICATIONS_ACTION),
                    UPDATES => Some(update_label),
                    _ => self.access.get().button(),
                }
                .map_or("", |label| self.label(label));
                let fill_color = if pressed { palette.pressed } else { row.field };
                let mut face = bounds;
                if id == UPDATES && pressed {
                    let inset_x = ((bounds.right - bounds.left) as f32 * 0.02).round() as i32;
                    let inset_y = ((bounds.bottom - bounds.top) as f32 * 0.02).round() as i32;
                    let _ = InflateRect(&mut face, -inset_x, -inset_y);
                }
                fill(dc, face, px(16, dpi), fill_color);
                if focused {
                    draw_focus(dc, face, dpi);
                }
                let label_color = mix(fill_color, row.control_text, update_opacity);
                text(dc, self.fonts.get()[0], label, face, label_color, DT_CENTER);
            }
            THEME | DENSITY | POSITION | LANGUAGE | DISPLAY => {
                let center = matches!(id, LANGUAGE | DISPLAY);
                let display_label;
                let label = if id == DISPLAY && drawing.itemData != 0 {
                    display_label = self.display_label(drawing.itemData as u32);
                    &display_label
                } else {
                    options(id)
                        .get(drawing.itemID as usize)
                        .map_or("", |&label| self.label(label))
                };
                fill(
                    dc,
                    bounds,
                    0,
                    if pressed {
                        palette.selection
                    } else {
                        palette.list
                    },
                );
                text(
                    dc,
                    self.fonts.get()[0],
                    label,
                    rect(
                        bounds.left + if center { 0 } else { px(10, dpi) },
                        bounds.top,
                        bounds.right,
                        bounds.bottom,
                    ),
                    palette.control_text,
                    if center { DT_CENTER } else { DT_LEFT },
                );
            }
            _ => {}
        }
    }

    unsafe fn changed(&self, hwnd: HWND, dragging: bool) {
        let previous = self.config.get();
        let position = |id, message, value| {
            control(hwnd, id as i32).map_or(value, |control| {
                SendMessageW(control, message, WPARAM(0), LPARAM(0)).0 as i32
            })
        };
        let config = Config {
            width: position(TRACK[0], TBM_GETPOS, previous.width),
            duration_tenths: position(TRACK[1], TBM_GETPOS, previous.duration_tenths),
            opacity: position(TRACK[2], TBM_GETPOS, previous.opacity),
            single: position(DENSITY, CB_GETCURSEL, i32::from(previous.single)) == 1,
            anchor: Anchor::ALL
                .get(position(POSITION, CB_GETCURSEL, previous.anchor as i32) as usize)
                .copied()
                .unwrap_or(previous.anchor),
            theme: Theme::ALL
                .get(position(THEME, CB_GETCURSEL, previous.theme as i32) as usize)
                .copied()
                .unwrap_or(previous.theme),
        };
        self.config.set(config);
        if previous.anchor != config.anchor {
            self.update_reposition_button(hwnd);
        }
        let was_dragging = self.dragging.replace(dragging);
        if previous == config && was_dragging == dragging {
            return;
        }
        self.values(hwnd, config, Some(previous));
        if dragging {
            if self.preview_timer.get() {
                self.pending_preview.set(Some(config));
            } else {
                self.preview(hwnd, config);
            }
        } else {
            let _ = KillTimer(hwnd, PREVIEW_TIMER);
            self.preview_timer.set(false);
            self.pending_preview.set(None);
            self.send_change(config, 2);
        }
    }

    unsafe fn preview(&self, hwnd: HWND, config: Config) {
        self.send_change(config, 1);
        self.preview_timer
            .set(SetTimer(hwnd, PREVIEW_TIMER, PREVIEW_INTERVAL_MS, None) != 0);
    }

    unsafe fn send_change(&self, config: Config, action: isize) {
        let _ = PostMessageW(
            self.controller,
            CHANGED,
            WPARAM(config.encode() as usize),
            LPARAM(action),
        );
    }

    fn format_value(&self, index: usize, value: i32) -> String {
        match index {
            0 => format!("{value} DIP"),
            1 => format!(
                "{}.{} {}",
                value / 10,
                value % 10,
                self.label(design::SECONDS_UNIT)
            ),
            _ => format!("{value}%"),
        }
    }

    unsafe fn values(&self, hwnd: HWND, config: Config, previous: Option<Config>) {
        let old = previous.map(slider_values);
        for (index, value) in slider_values(config).into_iter().enumerate() {
            if old.is_some_and(|old| old[index] == value) {
                continue;
            }
            if let Ok(control) = control(hwnd, VALUE[index] as i32) {
                set_text(control, &self.format_value(index, value));
                let _ = InvalidateRect(control, None, false);
            }
        }
    }
}

unsafe fn control(panel: HWND, id: i32) -> windows::core::Result<HWND> {
    GetDlgItem(panel, id).or_else(|_| GetDlgItem(GetDlgItem(panel, PAGE_HOST)?, id))
}

unsafe fn swap_pages(old: HWND, new: HWND) -> windows::core::Result<()> {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    let batch = BeginDeferWindowPos(2)?;
    let batch = DeferWindowPos(
        batch,
        old,
        None,
        0,
        0,
        0,
        0,
        flags | SWP_HIDEWINDOW | SWP_NOZORDER,
    )?;
    let batch = DeferWindowPos(batch, new, HWND_TOP, 0, 0, 0, 0, flags | SWP_SHOWWINDOW)?;
    EndDeferWindowPos(batch)
}

fn choice_page(id: u16) -> Page {
    if matches!(id, LANGUAGE | DISPLAY) {
        Page::General
    } else {
        Page::Appearance
    }
}

fn slider_values(config: Config) -> [i32; 3] {
    [config.width, config.duration_tenths, config.opacity]
}

fn switch_state(enabled: bool) -> Text {
    if enabled {
        design::STARTUP_ON
    } else {
        design::STARTUP_OFF
    }
}

unsafe fn place_control(control: HWND, bounds: RECT, font: HFONT, repaint: bool) {
    SendMessageW(control, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0));
    let _ = MoveWindow(
        control,
        bounds.left,
        bounds.top,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top,
        repaint,
    );
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            for font in self.fonts.get() {
                let _ = DeleteObject(font);
            }
        }
    }
}

unsafe fn child(
    parent: HWND,
    class: PCWSTR,
    title: &str,
    style: WINDOW_STYLE,
    id: u16,
) -> windows::core::Result<HWND> {
    let title = wide(title);
    CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class,
        PCWSTR(title.as_ptr()),
        WS_CHILD | WS_VISIBLE | style,
        0,
        0,
        0,
        0,
        parent,
        HMENU(id as usize as *mut _),
        instance(),
        None,
    )
}

fn options(id: u16) -> &'static [Text] {
    match id {
        THEME => THEMES,
        DENSITY => DENSITIES,
        LANGUAGE => LANGUAGES,
        POSITION => POSITIONS,
        _ => &[],
    }
}

unsafe fn add_option(combo: HWND, label: &str) -> isize {
    let label = wide(label);
    SendMessageW(
        combo,
        CB_ADDSTRING,
        WPARAM(0),
        LPARAM(label.as_ptr() as isize),
    )
    .0
}

unsafe fn set_text(hwnd: HWND, text: &str) {
    let text = wide(text);
    let _ = SetWindowTextW(hwnd, PCWSTR(text.as_ptr()));
}

fn control_row(id: u16) -> Option<i32> {
    let row = match id {
        STARTUP => design::STARTUP_ROW,
        UPDATES => design::UPDATES_ROW,
        ACCESS => design::ACCESS_ROW,
        STATUS | SYSTEM_NOTIFICATIONS => design::STATUS_ROW,
        WECHAT_ALERTS => design::WECHAT_ROW,
        REPOSITION => design::REPOSITION_ROW,
        _ => {
            return [
                (&CHOICES[..], &CHOICE_ROWS[..]),
                (&CHOICE_LABEL_IDS[..], &CHOICE_ROWS[..]),
                (&TRACK[..], &SLIDER_ROWS[..]),
                (&VALUE[..], &SLIDER_ROWS[..]),
                (&SLIDER_LABEL_IDS[..], &SLIDER_ROWS[..]),
            ]
            .into_iter()
            .find_map(|(ids, rows)| {
                ids.iter()
                    .position(|&control| control == id)
                    .map(|index| rows[index])
            });
        }
    };
    Some(row)
}

unsafe fn control_style(hwnd: HWND) -> (&'static Palette, RowColors) {
    if let Ok(parent) = GetParent(hwnd).and_then(|page| GetParent(page)) {
        let pointer = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const Panel;
        if let Some(panel) = pointer.as_ref() {
            return (
                panel.colors(),
                panel.control_row_colors(GetDlgCtrlID(hwnd) as u16),
            );
        }
    }
    (&design::DARK, RowColors::new(&design::DARK, 0.0, true))
}

unsafe extern "system" fn slider_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_PAINT | WM_PRINTCLIENT if wparam.0 != 0 => {
            paint_slider(hwnd, HDC(wparam.0 as *mut _));
            LRESULT(0)
        }
        WM_PAINT => {
            // Windows invalidates only the native thumb. Our track and focus ring can extend past it.
            let _ = InvalidateRect(hwnd, None, false);
            let mut paint = PAINTSTRUCT::default();
            paint_slider(hwnd, BeginPaint(hwnd, &mut paint));
            let _ = EndPaint(hwnd, &paint);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SETFOCUS | WM_KILLFOCUS => {
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
            let _ = InvalidateRect(hwnd, None, false);
            result
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
            let _ = InvalidateRect(hwnd, None, false);
            result
        }
        WM_CAPTURECHANGED => {
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
            let _ = InvalidateRect(hwnd, None, false);
            if let Ok(parent) = GetParent(hwnd) {
                let _ = PostMessageW(
                    parent,
                    WM_HSCROLL,
                    WPARAM(TB_ENDTRACK as usize),
                    LPARAM(hwnd.0 as isize),
                );
            }
            result
        }
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(slider_proc), subclass);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_slider(slider: HWND, dc: HDC) {
    let (palette, row) = control_style(slider);
    let mut bounds = RECT::default();
    let _ = GetClientRect(slider, &mut bounds);
    fill(dc, bounds, 0, row.background);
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
    let dpi = GetDpiForWindow(slider).max(96);
    let scale = |value| px(value, dpi);
    let x = (thumb.left + thumb.right) / 2;
    let y = (bounds.top + bounds.bottom) / 2;
    let radius = if GetCapture() == slider {
        px(7, dpi)
    } else {
        scale(6)
    };
    let half_track = scale(3);
    fill(
        dc,
        rect(channel.left, y - half_track, channel.right, y + half_track),
        scale(6),
        palette.switch_off,
    );
    if x > channel.left {
        fill(
            dc,
            rect(channel.left, y - half_track, x, y + half_track),
            scale(6),
            row.text,
        );
    }
    if GetFocus() == slider {
        let halo = radius + scale(3);
        fill(
            dc,
            rect(x - halo, y - halo, x + halo, y + halo),
            halo * 2,
            palette.focus,
        );
    }
    fill(
        dc,
        rect(x - radius, y - radius, x + radius, y + radius),
        radius * 2,
        0xffffff,
    );
}

unsafe extern "system" fn combo_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_PAINT | WM_PRINTCLIENT => {
            let (_, row) = control_style(hwnd);
            let mut paint = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT {
                BeginPaint(hwnd, &mut paint)
            } else {
                HDC(wparam.0 as *mut _)
            };
            let mut bounds = RECT::default();
            let _ = GetClientRect(hwnd, &mut bounds);
            let dpi = GetDpiForWindow(hwnd).max(96);
            let scale = |value| px(value, dpi);
            let font = HFONT(SendMessageW(hwnd, WM_GETFONT, WPARAM(0), LPARAM(0)).0 as *mut _);
            let is_focused = GetFocus() == hwnd;
            fill(dc, bounds, 0, row.background);
            fill(dc, bounds, scale(16), row.field);
            if is_focused {
                draw_focus(dc, bounds, dpi);
            }
            let mut selected = [0u16; 64];
            let length = GetWindowTextW(hwnd, &mut selected);
            if length > 0 {
                let center = matches!(GetDlgCtrlID(hwnd) as u16, LANGUAGE | DISPLAY);
                text(
                    dc,
                    font,
                    &String::from_utf16_lossy(&selected[..length as usize]),
                    rect(
                        scale(if center { 26 } else { 11 }),
                        0,
                        bounds.right - scale(26),
                        bounds.bottom,
                    ),
                    row.control_text,
                    if center { DT_CENTER } else { DT_LEFT },
                );
            }
            let cx = bounds.right - scale(16);
            let cy = bounds.bottom / 2;
            let old_color = SetDCPenColor(dc, rgb(row.detail));
            let previous = SelectObject(dc, GetStockObject(DC_PEN));
            let _ = MoveToEx(dc, cx - scale(4), cy - scale(2), None);
            let _ = LineTo(dc, cx, cy + scale(2));
            let _ = LineTo(dc, cx + scale(5), cy - scale(3));
            SelectObject(dc, previous);
            let _ = SetDCPenColor(dc, old_color);
            if msg == WM_PAINT {
                let _ = EndPaint(hwnd, &paint);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SETFOCUS | WM_KILLFOCUS | CB_SETCURSEL => {
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
            let _ = InvalidateRect(hwnd, None, false);
            result
        }
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(combo_proc), subclass);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

fn rgb(color: u32) -> COLORREF {
    COLORREF(((color & 0xff) << 16) | (color & 0xff00) | (color >> 16))
}

fn mix(background: u32, foreground: u32, opacity: f32) -> u32 {
    [0, 8, 16].into_iter().fold(0, |color, shift| {
        let start = ((background >> shift) & 255) as f32;
        let end = ((foreground >> shift) & 255) as f32;
        color | (((start + (end - start) * opacity).round() as u32) << shift)
    })
}

unsafe fn tabular_text(dc: HDC, font: HFONT, value: &str, bounds: RECT, color: u32) {
    let previous = SelectObject(dc, font);
    let mut glyph = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &[u16::from(b'0')], &mut glyph);
    let digit_width = glyph.cx;
    let top = bounds.top + (bounds.bottom - bounds.top - glyph.cy) / 2;
    let text = wide(value);
    let text = &text[..text.len() - 1];
    let mut advances = [0; 16];
    if text.len() <= advances.len() {
        for (character, advance) in text.iter().zip(advances.iter_mut()) {
            *advance = if (u16::from(b'0')..=u16::from(b'9')).contains(character) {
                digit_width
            } else {
                let _ = GetTextExtentPoint32W(dc, std::slice::from_ref(character), &mut glyph);
                glyph.cx
            };
        }
        let _ = SetBkMode(dc, TRANSPARENT);
        let _ = SetTextColor(dc, rgb(color));
        let _ = ExtTextOutW(
            dc,
            (bounds.right - advances[..text.len()].iter().sum::<i32>()).max(bounds.left),
            top,
            ETO_CLIPPED,
            Some(&bounds),
            PCWSTR(text.as_ptr()),
            text.len() as u32,
            Some(advances.as_ptr()),
        );
    }
    SelectObject(dc, previous);
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

unsafe fn fill(dc: HDC, bounds: RECT, diameter: i32, color: u32) {
    let brush = GetStockObject(DC_BRUSH);
    let previous_color = SetDCBrushColor(dc, rgb(color));
    if diameter == 0 {
        FillRect(dc, &bounds, HBRUSH(brush.0));
    } else {
        let previous_brush = SelectObject(dc, brush);
        let previous_pen = SelectObject(dc, GetStockObject(NULL_PEN));
        let _ = RoundRect(
            dc,
            bounds.left,
            bounds.top,
            bounds.right,
            bounds.bottom,
            diameter,
            diameter,
        );
        SelectObject(dc, previous_pen);
        SelectObject(dc, previous_brush);
    }
    let _ = SetDCBrushColor(dc, previous_color);
}

unsafe fn draw_focus(dc: HDC, mut bounds: RECT, dpi: u32) {
    let inset = px(3, dpi);
    let _ = InflateRect(&mut bounds, -inset, -inset);
    let _ = DrawFocusRect(dc, &bounds);
}

unsafe fn text(
    dc: HDC,
    font: HFONT,
    value: &str,
    mut bounds: RECT,
    color: u32,
    alignment: DRAW_TEXT_FORMAT,
) {
    let previous = SelectObject(dc, font);
    let _ = SetBkMode(dc, TRANSPARENT);
    let _ = SetTextColor(dc, rgb(color));
    let mut value = wide(value);
    DrawTextW(
        dc,
        &mut value,
        &mut bounds,
        DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | alignment,
    );
    SelectObject(dc, previous);
}
