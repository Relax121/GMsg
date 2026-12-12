mod scene;
use render::frame::Frame;
use scene::Item;
mod apps;
mod controls;
mod dropdown;
mod navigation;
mod preview;
mod resize;
pub(super) mod smooth;
mod transition;
use std::{
    cell::{Cell, RefCell},
    io::Write,
    mem::size_of,
    num::NonZeroU32,
    path::Path,
    time::Instant,
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::{
            Dwm::{
                DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_COLOR_NONE,
                DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
            },
            Gdi::*,
        },
        System::SystemServices::{SS_CENTERIMAGE, SS_NOTIFY, SS_OWNERDRAW},
        UI::{
            Controls::*,
            HiDpi::*,
            Input::KeyboardAndMouse::{
                EnableWindow, GetCapture, GetFocus, IsWindowEnabled, SetFocus, TrackMouseEvent,
                TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_F4, VK_SPACE, VK_UP,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

use super::{
    displays, instance, listener::Notice, notification_monitor, position_picker, render, startup,
    ui_font, wide, CARD_OPTIONS_CHANGED, CHANGED, CHECK_UPDATES, CLOSED_SETTINGS, DISPLAY_CHANGED,
    LANGUAGE_CHANGED, OPEN_SYSTEM_NOTIFICATIONS, POSITION_PICKED, PRIMARY_DISPLAY, REQUEST_ACCESS,
    SEND_DEMO, TOGGLE_STARTUP,
};
use crate::core::{px, Anchor, CardOptions, Config, Placement, Point, Theme};
use crate::design::{self, Language, Palette, Text};

pub const CLASS: PCWSTR = w!("GMsg.Settings");
pub(super) const PAGE_CLASS: PCWSTR = w!("GMsg.SettingsPage");
const MINIMIZE: u16 = 164;
const MUTE: u16 = 162;
const UNDO: u16 = 163;
const UNDO_TIMER: usize = 3;
const STACK_TIMER: usize = 4;
const RULE_TIMER: usize = 5;
const PREVIEW_SURFACE: u16 = 167;
const PREVIEW_LAYOUT: u32 = WM_APP + 40;
pub(super) const SHOW_STATUS: u32 = WM_APP + 41;
const PAGE_HOST: i32 = 140;
const PAGE_TOP: i32 = design::ROW_RECT[1] - design::LIST_PADDING;
const PAGE_HEIGHT: i32 = design::SAMPLE_TEST_RECT[1] - PAGE_TOP;
const TRACK: [u16; 3] = [100, 101, 102];
const VALUE: [u16; 3] = [103, 104, 105];
const SLIDER_LABEL_IDS: [u16; 3] = [141, 142, 143];
const CHOICE_LABEL_IDS: [u16; 7] = [144, 145, 146, 147, 148, 149, 161];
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
const DISPLAY: u16 = 127;
const HIDE_BODY: u16 = 128;
const STACK: u16 = 129;
const RESET: u16 = 133;
const SOURCE_OPEN: u16 = 165;
const SOURCE_CANCEL: u16 = 166;
const SOURCE_INPUT: u16 = 151;
const SOURCE_ADD: u16 = 152;
const SOURCE_LAST: u16 = 153;
const SOURCE_HIDE: u16 = 155;
const SOURCE_MUTE: u16 = 156;
const SOURCE_BLOCK: u16 = 157;
const SOURCE_REMOVE: u16 = 158;
const SOURCE_FEEDBACK: u16 = 159;
const SOUND: u16 = 160;
const RULE_ROW: u16 = 170;
const RULE_LAST: u16 = 173;
const PREVIOUS: u16 = 174;
const NEXT: u16 = 175;
const PRESET: u16 = 180;
const PRESET_LAST: u16 = 184;
const PRESETS: [(&str, &str); 5] = [
    ("QQ", "QQ.exe"),
    ("Telegram", "Telegram.exe"),
    ("Lark", "Feishu.exe"),
    ("DingTalk", "DingTalk.exe"),
    ("Discord", "Discord.exe"),
];
const SOURCE_ACTIONS: [u16; 4] = [SOURCE_HIDE, SOURCE_MUTE, SOURCE_BLOCK, SOURCE_REMOVE];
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
const CHOICES: [u16; 7] = [THEME, DENSITY, POSITION, LANGUAGE, DISPLAY, STACK, SOUND];
const CHOICE_LABELS: [Text; 7] = [
    design::THEME_LABEL,
    design::DENSITY_LABEL,
    design::POSITION_LABEL,
    design::LANGUAGE_LABEL,
    design::DISPLAY_LABEL,
    design::STACK_LABEL,
    design::SOUND_LABEL,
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

// The selected tab and user size (in resize) survive a trip to the tray.
// Child HWNDs, caches and fonts are still released on minimize.
thread_local! { static LAST_PAGE: Cell<Page> = const { Cell::new(Page::General) }; }

impl Page {
    const ALL: [Self; 3] = [Self::General, Self::Appearance, Self::Special];
    const LABELS: [Text; 3] = [
        design::GENERAL_LABEL,
        design::APPEARANCE_LABEL,
        design::GMSG_LABEL,
    ];
}

const SLIDER_ROWS: [i32; 3] = [design::WIDTH_ROW, design::DURATION_ROW, design::OPACITY_ROW];
const CHOICE_ROWS: [i32; 7] = [
    design::THEME_ROW,
    design::DENSITY_ROW,
    design::POSITION_ROW,
    design::LANGUAGE_ROW,
    design::DISPLAY_ROW,
    design::STACK_ROW,
    design::SOUND_ROW,
];
const SLIDER_LABELS: [Text; 3] = [
    design::WIDTH_LABEL,
    design::DURATION_LABEL,
    design::OPACITY_LABEL,
];
const BUTTON_LABELS: [(u16, Text); 7] = [
    (DEMO, design::SAMPLE_TEST_LABEL),
    (REPOSITION, design::REPOSITION_LABEL),
    (SYSTEM_NOTIFICATIONS, design::SYSTEM_NOTIFICATIONS_ACTION),
    (UPDATES, design::UPDATES_LABEL),
    (RESET, design::RESET_APPEARANCE),
    (SOURCE_ADD, design::SOURCE_ADD),
    (SOURCE_LAST, design::SOURCE_LAST),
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum HoverTarget {
    #[default]
    None,
    Row(u8),
    Button(u16),
    Preview,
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

enum Undo {
    Appearance(Config, usize),
    Rule(usize, super::rules::Rule),
}

struct Panel {
    controller: HWND,
    // Effective settings scale (monitor DPI multiplied by the user's zoom).
    dpi: Cell<u32>,
    monitor_dpi: Cell<u32>,
    resize_origin: Cell<SIZE>,
    drag_layer: RefCell<Option<resize::DragLayer>>,
    resize_fallback: Cell<bool>,
    font_key: Cell<Option<(Language, [i32; 5])>>,
    // Body, page value, heading, active tab, control, caption, brand, section label.
    fonts: Cell<[HFONT; 8]>,
    scene: RefCell<Option<scene::Scene>>,
    navigation: navigation::Navigation,
    hover: Cell<Hover>,
    tracked_mouse: Cell<HWND>,
    light: Cell<bool>,
    page: Cell<Page>,
    language: Cell<Language>,
    picker: Cell<HWND>,
    custom_offset: Cell<Option<Point>>,
    motion_timer: Cell<bool>,
    motion: Cell<Option<transition::PageMotion>>,
    update_started: Cell<Option<u64>>,
    status: Cell<Text>,
    access: Cell<Access>,
    startup: Cell<startup::State>,
    resolved_startup: Cell<startup::State>,
    display: Cell<u32>,
    config: Cell<Config>,
    card_options: Cell<CardOptions>,
    dragging: Cell<bool>,
    preview_timer: Cell<bool>,
    pending_preview: Cell<Option<Config>>,
    preview_cache: RefCell<Option<preview::Cache>>,
    preview_motion: Cell<crate::core::stack::Spread>,
    preview_extra: Cell<i32>,
    undo: RefCell<Option<Undo>>,
    save_ok: Cell<Option<bool>>,
    preview_running: Cell<bool>,
    segment_motion: Cell<[Option<controls::Segment>; CHOICES.len()]>,
    switch_motion: Cell<[Option<controls::SwitchMotion>; 2]>,
    dropdown: RefCell<Option<dropdown::Menu>>,
    permission_open: Cell<bool>,
    composing: Cell<bool>,
    rule_page: Cell<usize>,
    selected_rule: Cell<Option<usize>>,
    rule_rows: RefCell<Vec<super::rules::Rule>>,
}

pub(super) struct Initial {
    pub controller: HWND,
    pub config: Config,
    pub card_options: CardOptions,
    pub display: u32,
    pub custom_offset: Option<Point>,
    pub light: bool,
    pub language: Language,
    pub status: Text,
    pub access: Access,
    pub startup: startup::State,
}

pub(super) fn show(initial: Initial) -> windows::core::Result<HWND> {
    unsafe {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        let _ = InitCommonControlsEx(&controls);
        let bounds = resize::initial_bounds(!initial.controller.is_invalid());
        CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            super::NAME,
            WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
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
        card_options: CardOptions::default(),
        display: PRIMARY_DISPLAY,
        custom_offset: None,
        light: false,
        language: Language::Chinese,
        status: design::PREVIEW_STATUS,
        access: Access::Preview,
        startup: startup::State::Unavailable,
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
        if let Some(panel) = panel.as_ref() {
            panel.startup.set(state);
            // Windows reports Checking between the old and new states. Keep the
            // last confirmed position while waiting, including when turning off.
            if state != startup::State::Checking {
                let previous = panel.resolved_startup.replace(state);
                if startup_available(previous)
                    && startup_available(state)
                    && (previous == startup::State::On) != (state == startup::State::On)
                {
                    panel.animate_switch(window, STARTUP, previous == startup::State::On);
                }
            }
            let Ok(button) = control(window, STARTUP as i32) else {
                return;
            };
            set_text(button, &panel.startup_label());
            let _ = EnableWindow(button, startup_available(state));
            if !startup_available(state)
                && panel.hover.get().target == HoverTarget::Row(design::STARTUP_ROW as u8)
            {
                panel.set_hover(window, HoverTarget::None);
            }
            panel.invalidate_hover(window, HoverTarget::Row(design::STARTUP_ROW as u8));
            scene::invalidate(button);
        }
    }
}

fn startup_available(state: startup::State) -> bool {
    !matches!(
        state,
        startup::State::Unavailable | startup::State::Checking
    )
}

pub fn set_status(window: HWND, status: Text, access: Access) {
    unsafe {
        let panel = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Panel;
        if let Some(panel) = panel.as_ref() {
            panel.status.set(status);
            if let Ok(pill) = control(window, MUTE as i32) {
                scene::invalidate(pill);
            }
            panel.set_item_text(window, STATUS, status);
            let previous_access = panel.access.replace(access);
            if previous_access != access {
                if access.button().is_some() && !panel.permission_open.get() {
                    panel.set_permission_open(window, true);
                } else {
                    panel.update_access_button(window);
                }
            }
            if let Ok(host) = GetDlgItem(window, PAGE_HOST) {
                scene::invalidate(host);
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
            panel.settle_page(window);
            panel.set_title_bar(window);
            let _ = RedrawWindow(window, None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }
}

unsafe fn hide_frame_border(hwnd: HWND) {
    // This is a DWM sentinel, not a color to convert to BGR.
    let none = COLORREF(DWMWA_COLOR_NONE);
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        (&none as *const COLORREF).cast(),
        size_of::<COLORREF>() as u32,
    );
}

pub unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The full frame is drawn by the app. Keep the native sizing loop and cursors.
    match msg {
        // WS_THICKFRAME supplies sizing behavior only. The client covers the
        // entire window, including the strips exposed during a resize.
        WM_NCCALCSIZE | WM_NCPAINT => return LRESULT(0),
        WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, wparam, LPARAM(-1)),
        _ => {}
    }
    if msg == WM_CREATE {
        let create = &*(lparam.0 as *const CREATESTRUCTW);
        let initial = &*(create.lpCreateParams as *const Initial);
        let panel = Box::new(Panel {
            controller: initial.controller,
            dpi: Cell::new(resize::client_scale(create.cx, create.cy)),
            monitor_dpi: Cell::new(GetDpiForWindow(hwnd).max(96)),
            resize_origin: Cell::new(SIZE {
                cx: create.cx,
                cy: create.cy,
            }),
            drag_layer: Default::default(),
            resize_fallback: Cell::new(false),
            font_key: Cell::new(None),
            fonts: Cell::new([HFONT::default(); 8]),
            scene: Default::default(),
            navigation: Default::default(),
            hover: Cell::new(Hover::default()),
            tracked_mouse: Cell::new(HWND::default()),
            light: Cell::new(initial.light),
            page: Cell::new(Page::General),
            language: Cell::new(initial.language),
            picker: Cell::new(HWND::default()),
            custom_offset: Cell::new(initial.custom_offset),
            motion_timer: Cell::new(false),
            motion: Cell::new(None),
            update_started: Cell::new(None),
            status: Cell::new(initial.status),
            access: Cell::new(initial.access),
            startup: Cell::new(initial.startup),
            resolved_startup: Cell::new(initial.startup),
            display: Cell::new(initial.display),
            config: Cell::new(initial.config),
            card_options: Cell::new(initial.card_options),
            dragging: Cell::new(false),
            preview_timer: Cell::new(false),
            pending_preview: Cell::new(None),
            preview_cache: Default::default(),
            preview_motion: Default::default(),
            preview_extra: Cell::new(0),
            undo: Default::default(),
            save_ok: Cell::new(None),
            preview_running: Cell::new(false),
            segment_motion: Default::default(),
            switch_motion: Cell::new([None; 2]),
            dropdown: Default::default(),
            permission_open: Cell::new(initial.access.button().is_some()),
            composing: Cell::new(false),
            rule_page: Cell::new(0),
            selected_rule: Cell::new(None),
            rule_rows: Default::default(),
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
        panel.layout(hwnd);
        return LRESULT(0);
    }

    let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Panel;
    let Some(panel) = pointer.as_ref() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_GETMINMAXINFO => {
            panel.track_limits(hwnd, &mut *(lparam.0 as *mut MINMAXINFO));
            return LRESULT(0);
        }
        WM_ENTERSIZEMOVE => {
            panel.settle_page(hwnd);
            panel.resize_fallback.set(false);
            panel.begin_resize(hwnd);
            return LRESULT(0);
        }
        WM_EXITSIZEMOVE => {
            panel.remember_size(hwnd);
            panel.finish_resize(hwnd);
            hide_frame_border(hwnd);
            return LRESULT(0);
        }
        WM_THEMECHANGED | WM_DWMCOMPOSITIONCHANGED => {
            let result = DefWindowProcW(hwnd, msg, wparam, lparam);
            panel.set_title_bar(hwnd);
            let _ = InvalidateRect(hwnd, None, false);
            return result;
        }
        WM_CANCELMODE => {
            panel.finish_resize(hwnd);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_TIMER if wparam.0 == resize::SETTLE_TIMER => panel.settle_resize(hwnd),
        WM_SIZING => {
            panel.constrain(hwnd, wparam.0 as u32, &mut *(lparam.0 as *mut RECT));
            return LRESULT(1);
        }
        WM_SIZE if wparam.0 as u32 != SIZE_MINIMIZED => {
            panel.resized(hwnd);
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let mut point = POINT {
                x: lparam.0 as i16 as i32,
                y: (lparam.0 >> 16) as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut point);
            if let Some(edge) = resize::edge(hwnd, point, panel.monitor_dpi.get()) {
                return LRESULT(edge as isize);
            }
            if point.y >= 0
                && point.y < px(PAGE_TOP, panel.dpi.get())
                && ChildWindowFromPointEx(hwnd, point, CWP_SKIPINVISIBLE) == hwnd
            {
                return LRESULT(HTCAPTION as isize);
            }
            return LRESULT(HTCLIENT as isize);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            panel.paint(hwnd, dc);
            let _ = EndPaint(hwnd, &paint);
        }
        WM_PRINTCLIENT => panel.paint(hwnd, HDC(wparam.0 as *mut _)),
        WM_DPICHANGED => {
            if let Some(bounds) = (lparam.0 as *const RECT).as_ref() {
                panel.change_monitor(hwnd, (wparam.0 as u32 & 0xffff).max(96), bounds);
                hide_frame_border(hwnd);
            }
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT => {
            let child = HWND(lparam.0 as *mut _);
            let dc = HDC(wparam.0 as *mut _);
            let id = GetDlgCtrlID(child) as u16;
            let (background, color) = if msg == WM_CTLCOLOREDIT {
                let row = panel.control_row_colors(id);
                (row.field, row.control_text)
            } else if msg == WM_CTLCOLORLISTBOX {
                let palette = panel.colors();
                (palette.list, palette.control_text)
            } else {
                let row = panel.control_row_colors(id);
                (row.background, row.text)
            };
            let _ = SetTextColor(dc, rgb(color));
            let _ = SetBkColor(dc, rgb(background));
            let _ = SetDCBrushColor(dc, rgb(background));
            return LRESULT(GetStockObject(DC_BRUSH).0 as isize);
        }
        PREVIEW_LAYOUT if panel.page.get() == Page::Appearance => {
            if let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) {
                panel.layout_preview(host);
            }
        }
        SHOW_STATUS => {
            panel.show_page(hwnd, Page::General);
            let action = if matches!(
                panel.status.get(),
                design::PAUSED_STATUS | design::DND_STATUS
            ) {
                MUTE
            } else {
                ACCESS
            };
            if action == ACCESS && panel.access.get().button().is_some() {
                panel.set_permission_open(hwnd, true);
            }
            if let Ok(button) = control(hwnd, action as i32) {
                let _ = SetFocus(button);
            }
        }
        super::SAVED => {
            panel.save_ok.set(Some(wparam.0 != 0));
            let _ = InvalidateRect(hwnd, Some(&panel.area(170, 515, 320, 48)), false);
        }
        super::RULES_UPDATED => {
            panel.update_rule_buttons(hwnd);
            if wparam.0 == 0 {
                panel.show_page(hwnd, Page::Special);
                panel.set_item_text(hwnd, SOURCE_FEEDBACK, design::SOURCE_ERROR);
            }
        }
        WM_TIMER if wparam.0 == RULE_TIMER => {
            let _ = KillTimer(hwnd, RULE_TIMER);
            panel.update_rule_buttons(hwnd);
        }
        WM_TIMER if wparam.0 == UNDO_TIMER => panel.clear_undo(hwnd),
        WM_TIMER if wparam.0 == STACK_TIMER => panel.step_preview(hwnd),
        WM_TIMER if wparam.0 == PREVIEW_TIMER => {
            let _ = KillTimer(hwnd, PREVIEW_TIMER);
            panel.preview_timer.set(false);
            if let Some(config) = panel.pending_preview.take() {
                panel.preview(hwnd, config);
            }
        }
        WM_TIMER if wparam.0 == transition::WARM_TIMER => panel.warm_page(hwnd),
        WM_TIMER if wparam.0 == MOTION_TIMER => panel.animate(hwnd),
        WM_DISPLAYCHANGE => {
            panel.release_pages(hwnd);
            if let Ok(combo) = control(hwnd, DISPLAY as i32) {
                panel.set_options(combo, DISPLAY, 0);
            }
        }
        WM_MEASUREITEM if wparam.0 == 0 => {
            let item = &mut *(lparam.0 as *mut MEASUREITEMSTRUCT);
            if item.CtlType == ODT_MENU && panel.measure_menu(item) {
                return LRESULT(1);
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_DRAWITEM => {
            let drawing = &*(lparam.0 as *const DRAWITEMSTRUCT);
            if drawing.CtlType == ODT_MENU {
                panel.draw_menu(drawing);
            } else {
                // Native accessibility clients can still open the combo list.
                if drawing.CtlType == ODT_COMBOBOX && drawing.itemState.0 & ODS_COMBOBOXEDIT.0 == 0
                {
                    panel.draw_list_item(drawing);
                }
            }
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
                let step = match GetDlgCtrlID(source) as u16 {
                    100 => 2,
                    101 => 10,
                    _ => 1,
                };
                if step > 1 {
                    let raw = SendMessageW(source, TBM_GETPOS, WPARAM(0), LPARAM(0)).0;
                    let snapped = (raw + step / 2) / step * step;
                    if raw != snapped {
                        SendMessageW(source, TBM_SETPOS, WPARAM(1), LPARAM(snapped));
                    }
                }
                scene::invalidate(source);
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
                scene::invalidate(combo);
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
                STATUS if event == BN_CLICKED => {
                    panel.set_permission_open(hwnd, !panel.permission_open.get());
                }
                POSITION | DISPLAY if matches!(event, CBN_DROPDOWN | CBN_CLOSEUP) => {
                    // The native list can still be opened through accessibility APIs.
                    scene::invalidate(HWND(lparam.0 as *mut _));
                }
                MINIMIZE if event == BN_CLICKED => {
                    let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                MUTE if event == BN_CLICKED => panel.mute_options(hwnd),
                UNDO if event == BN_CLICKED => panel.undo_last(hwnd),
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
                    scene::invalidate(combo);
                }
                STACK if event == CBN_SELCHANGE => {
                    let combo = HWND(lparam.0 as *mut _);
                    let index = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                    if (0..crate::core::LIMIT as isize).contains(&index) {
                        panel.set_card_options(CardOptions {
                            limit: index as usize + 1,
                            ..panel.card_options.get()
                        });
                        panel.invalidate_preview(hwnd);
                        scene::invalidate(combo);
                    }
                }
                SOUND if event == CBN_SELCHANGE => {
                    let combo = HWND(lparam.0 as *mut _);
                    let index = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                    if matches!(index, 0 | 1) {
                        panel.set_card_options(CardOptions {
                            sound_off: index == 1,
                            ..panel.card_options.get()
                        });
                        scene::invalidate(combo);
                    }
                }
                HIDE_BODY if event == BN_CLICKED => {
                    let current = panel.card_options.get();
                    panel.set_card_options(CardOptions {
                        hide_body: !current.hide_body,
                        ..current
                    });
                    panel.animate_switch(hwnd, id, current.hide_body);
                    panel.refresh_hide_body(hwnd);
                }
                SOURCE_OPEN | SOURCE_CANCEL if event == BN_CLICKED => {
                    panel.compose(hwnd, id == SOURCE_OPEN);
                }
                SOURCE_INPUT if event == EN_CHANGE => {
                    if let Ok(status) = control(hwnd, SOURCE_FEEDBACK as i32) {
                        set_text(status, "");
                    }
                }
                RESET if event == BN_CLICKED => panel.reset_appearance(hwnd),
                RULE_ROW..=RULE_LAST | PREVIOUS | NEXT | PRESET..=PRESET_LAST
                    if event == BN_CLICKED =>
                {
                    panel.source_click(hwnd, id);
                }
                SOURCE_ADD | SOURCE_LAST | SOURCE_HIDE | SOURCE_MUTE | SOURCE_BLOCK
                | SOURCE_REMOVE
                    if event == BN_CLICKED =>
                {
                    panel.edit_rule(hwnd, id)
                }
                THEME | DENSITY | POSITION if event == CBN_SELCHANGE => {
                    if let Ok(combo) = control(hwnd, id as i32) {
                        scene::invalidate(combo);
                        if id == POSITION
                            && SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0
                                == Anchor::Custom as isize
                        {
                            panel.pick_position(hwnd);
                            return LRESULT(0);
                        }
                    }
                    panel.changed(hwnd, false);
                }
                REPOSITION if event == BN_CLICKED => panel.pick_position(hwnd),
                ACCESS if event == BN_CLICKED => {
                    let _ = PostMessageW(panel.controller, REQUEST_ACCESS, WPARAM(0), LPARAM(0));
                }
                DEMO if event == BN_CLICKED => {
                    let _ = PostMessageW(panel.controller, SEND_DEMO, WPARAM(0), LPARAM(0));
                }
                UPDATES if event == BN_CLICKED => {
                    if panel.update_started.get().is_none() {
                        panel.update_started.set(Some(super::tick()));
                        panel.invalidate_updates(hwnd);
                        if !panel.request_motion(hwnd) {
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
        WM_CLOSE | WM_SYSCOMMAND
            if msg == WM_CLOSE || matches!(wparam.0 as u32 & 0xfff0, SC_CLOSE | SC_MINIMIZE) =>
        {
            // The last coalesced position can still be pending when the panel closes.
            panel.send_change(panel.config.get(), 0);
            let _ = DestroyWindow(hwnd);
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let panel = Box::from_raw(pointer);
            if !panel.controller.is_invalid() {
                LAST_PAGE.set(panel.page.get());
            }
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
        if GetDlgCtrlID(hwnd) == resize::LAYER_ID {
            return resize::layer_message(parent, hwnd, msg, wparam, lparam);
        }
        match msg {
            WM_NCHITTEST => {
                // The rightmost edge of the page belongs to the window resize grip.
                let mut point = POINT {
                    x: lparam.0 as i16 as i32,
                    y: (lparam.0 >> 16) as i16 as i32,
                };
                let _ = ScreenToClient(parent, &mut point);
                if resize::edge(parent, point, GetDpiForWindow(parent).max(96)).is_some() {
                    return LRESULT(HTTRANSPARENT as isize);
                }
            }
            WM_COMMAND | WM_HSCROLL | WM_DRAWITEM | WM_MEASUREITEM | WM_CTLCOLORSTATIC
            | WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT => {
                return SendMessageW(parent, msg, wparam, lparam)
            }
            WM_ERASEBKGND => return LRESULT(1),

            WM_PAINT => {
                let _ = ValidateRect(hwnd, None);
                return LRESULT(0);
            }
            WM_PRINTCLIENT => return LRESULT(0),
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub(super) unsafe fn composer_key(window: HWND, message: &MSG) -> bool {
    if message.message != WM_KEYDOWN
        || !matches!(message.wParam.0, 13 | 27)
        || GetDlgCtrlID(message.hwnd) != SOURCE_INPUT as i32
        || !IsChild(window, message.hwnd).as_bool()
    {
        return false;
    }
    let action = if message.wParam.0 == 13 {
        SOURCE_ADD
    } else {
        SOURCE_CANCEL
    };
    SendMessageW(window, WM_COMMAND, WPARAM(action as usize), LPARAM(0));
    true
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
        let id = GetDlgCtrlID(source) as u16;
        if (TABS.contains(&id) || matches!(id, MUTE | MINIMIZE | DEMO | UPDATES | RESET))
            && GetParent(source).is_ok_and(|parent| parent == window)
        {
            if origin != source {
                MapWindowPoints(origin, source, std::slice::from_mut(&mut point));
            }
            let mut button = RECT::default();
            if GetClientRect(source, &mut button).is_ok() && PtInRect(&button, point).as_bool() {
                return HoverTarget::Button(id);
            }
            return HoverTarget::None;
        }
        let Ok(host) = GetDlgItem(window, PAGE_HOST) else {
            return HoverTarget::None;
        };
        if source != host && !IsChild(host, source).as_bool() {
            return HoverTarget::None;
        }
        if id == SOURCE_OPEN && GetParent(source).is_ok_and(|parent| parent == host) {
            return HoverTarget::Button(id);
        }
        if origin != host {
            MapWindowPoints(origin, host, std::slice::from_mut(&mut point));
        }
        point.x += px(design::SIDEBAR_WIDTH, self.dpi.get());
        point.y += px(PAGE_TOP, self.dpi.get());
        if self.page.get() == Page::Appearance && PtInRect(&self.preview_hit(), point).as_bool() {
            return HoverTarget::Preview;
        }
        if id == PREVIEW_SURFACE {
            return HoverTarget::None;
        }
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
        self.schedule_warmup(window, target);
        if target == HoverTarget::Preview || previous == HoverTarget::Preview {
            let _ = KillTimer(window, STACK_TIMER);
            SetTimer(
                window,
                STACK_TIMER,
                if target == HoverTarget::Preview {
                    180
                } else {
                    300
                },
                None,
            );
        }
        let mut hover = Hover {
            target,
            started: None,
        };
        let button_changed =
            matches!(previous, HoverTarget::Button(_)) || matches!(target, HoverTarget::Button(_));
        let animated = (button_changed || matches!(target, HoverTarget::Row(_)))
            && super::animations_enabled()
            && self.request_motion(window);
        if button_changed {
            self.navigation.hover(target, animated);
        }
        if animated && matches!(target, HoverTarget::Row(_)) {
            hover.started = NonZeroU32::new((super::tick() as u32).max(1));
        }
        self.hover.set(hover);
        self.invalidate_hover(window, previous);
        self.invalidate_hover(window, target);
    }

    unsafe fn invalidate_hover(&self, window: HWND, target: HoverTarget) {
        match target {
            HoverTarget::Row(row) => {
                let _ = InvalidateRect(window, Some(&self.row_frame(i32::from(row))), false);
            }
            HoverTarget::Button(id) => {
                if let Ok(button) = control(window, id as i32) {
                    scene::invalidate(button);
                }
            }
            HoverTarget::None | HoverTarget::Preview => {}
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

    fn switch_label(&self, title: Text, state: Text) -> String {
        format!("{} ({})", self.label(title), self.label(state))
    }

    fn hide_body_label(&self) -> String {
        self.switch_label(
            design::HIDE_BODY_LABEL,
            switch_state(self.card_options.get().hide_body),
        )
    }

    unsafe fn refresh_hide_body(&self, hwnd: HWND) {
        if let Ok(button) = control(hwnd, HIDE_BODY as i32) {
            set_text(button, &self.hide_body_label());
            scene::invalidate(button);
        }
    }

    unsafe fn set_card_options(&self, options: CardOptions) {
        self.card_options.set(options);
        let _ = PostMessageW(
            self.controller,
            CARD_OPTIONS_CHANGED,
            WPARAM(options.encode() as usize),
            LPARAM(0),
        );
    }

    unsafe fn reset_appearance(&self, hwnd: HWND) {
        self.offer_undo(
            hwnd,
            Undo::Appearance(self.config.get(), self.card_options.get().limit),
        );
        let defaults = Config {
            duration_tenths: 50,
            opacity: 100,
            single: false,
            anchor: self.config.get().anchor,
            ..Config::default()
        };
        self.apply_appearance(hwnd, defaults, 1);
    }

    unsafe fn apply_appearance(&self, hwnd: HWND, defaults: Config, limit: usize) {
        for (id, value) in TRACK.into_iter().zip(slider_values(defaults)) {
            if let Ok(track) = control(hwnd, id as i32) {
                SendMessageW(track, TBM_SETPOS, WPARAM(1), LPARAM(value as isize));
            }
        }
        for (id, value) in [
            (THEME, defaults.theme as usize),
            (DENSITY, usize::from(defaults.single)),
            (STACK, limit - 1),
        ] {
            if let Ok(combo) = control(hwnd, id as i32) {
                SendMessageW(combo, CB_SETCURSEL, WPARAM(value), LPARAM(0));
                scene::invalidate(combo);
            }
        }
        self.set_card_options(CardOptions {
            limit,
            ..self.card_options.get()
        });
        self.changed(hwnd, false);
        self.invalidate_preview(hwnd);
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
            let mut selected = None;
            let mut add_display = |number: u32, label: &str| {
                let index = add_option(combo, label);
                if index >= 0 {
                    SendMessageW(
                        combo,
                        CB_SETITEMDATA,
                        WPARAM(index as usize),
                        LPARAM(number as isize),
                    );
                    if number == self.display.get() {
                        selected = Some(index as usize);
                    }
                }
            };
            add_display(PRIMARY_DISPLAY, self.label(design::SHOW_PRIMARY));
            for display in displays.iter().filter(|display| !display.primary) {
                add_display(display.number, &self.display_label(display.number));
            }
            SendMessageW(
                combo,
                CB_SETCURSEL,
                WPARAM(selected.unwrap_or(0)),
                LPARAM(0),
            );
            let _ = EnableWindow(combo, displays.len() > 1);
            return;
        }
        for &option in options(id) {
            add_option(combo, self.label(option));
        }
        SendMessageW(combo, CB_SETCURSEL, WPARAM(selected), LPARAM(0));
    }

    fn display_label(&self, number: u32) -> String {
        match number {
            PRIMARY_DISPLAY => self.label(design::SHOW_PRIMARY).into(),
            _ => format!("{} {number}", self.label(design::DISPLAY_NAME)),
        }
    }

    unsafe fn edit_rule(&self, hwnd: HWND, action: u16) {
        let Ok(input) = control(hwnd, SOURCE_INPUT as i32) else {
            return;
        };
        let mut index = self.selected_rule.get().unwrap_or(usize::MAX);
        let mut removed = None;
        let mut existing_rule = false;
        let saved = super::APP.with_borrow_mut(|state| {
            let Some(app) = state.as_mut() else {
                return false;
            };
            if action == SOURCE_LAST {
                if app.last_sender.is_empty() {
                    return false;
                }
                set_text(input, &app.last_sender);
                return true;
            }
            app.change_rules(
                |rules| {
                    if action == SOURCE_ADD {
                        let mut source = [0; 201];
                        let length = GetWindowTextW(input, &mut source) as usize;
                        let source = String::from_utf16_lossy(&source[..length]);
                        let Some(rule) = super::rules::Rule::new(&source) else {
                            return false;
                        };
                        if let Some(existing) = rules
                            .iter()
                            .position(|existing| existing.sender.eq_ignore_ascii_case(&rule.sender))
                        {
                            index = existing;
                            existing_rule = true;
                            return true;
                        }
                        if rules.len() == super::rules::LIMIT {
                            return false;
                        }
                        index = rules.len();
                        rules.push(rule);
                        return true;
                    }
                    let Some(rule) = rules.get_mut(index) else {
                        return false;
                    };
                    match action {
                        SOURCE_HIDE => rule.hide_body = !rule.hide_body,
                        SOURCE_MUTE => {
                            let now = super::tick();
                            rule.mute_until = (!rule.muted(now)).then_some(now + 3_600_000);
                        }
                        SOURCE_BLOCK => rule.blocked = !rule.blocked,
                        SOURCE_REMOVE => {
                            removed = Some(rules.remove(index));
                        }
                        _ => return false,
                    }
                    true
                },
                action != SOURCE_MUTE,
            )
        });
        if saved && action == SOURCE_ADD {
            self.composing.set(false);
            set_text(input, "");
            self.rule_page.set(index / 4);
            self.selected_rule.set(Some(index));
        }
        if let Ok(status) = control(hwnd, SOURCE_FEEDBACK as i32) {
            set_text(
                status,
                if saved && existing_rule {
                    self.label(Text("已存在该规则", "This rule already exists"))
                } else if saved && action == SOURCE_ADD {
                    self.label(Text(
                        "已保存，按实际通知来源匹配",
                        "Saved. Applies to matching senders.",
                    ))
                } else if saved {
                    ""
                } else {
                    self.label(design::SOURCE_ERROR)
                },
            );
        }
        if saved {
            if let Some(rule) = removed {
                self.offer_undo(hwnd, Undo::Rule(index, rule));
            }
        }
        if saved && action == SOURCE_REMOVE {
            self.selected_rule.set(None);
        }
        self.update_rule_buttons(hwnd);
        if saved && action == SOURCE_ADD {
            if let Ok(button) = control(hwnd, (RULE_ROW + (index % 4) as u16) as i32) {
                let _ = SetFocus(button);
            }
        }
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
        self.refresh_hide_body(hwnd);
        self.update_rule_buttons(hwnd);
        self.set_item_text(hwnd, STATUS, self.status.get());
        self.update_access_button(hwnd);
        self.values(hwnd, self.config.get(), None);
        self.layout(hwnd);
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
        use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
        let rounded = DWMWCP_ROUND.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&rounded as *const i32).cast(),
            size_of::<i32>() as u32,
        );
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
        ] {
            let value = rgb(color);
            let _ = DwmSetWindowAttribute(
                hwnd,
                attribute,
                (&value as *const COLORREF).cast(),
                size_of::<COLORREF>() as u32,
            );
        }
        hide_frame_border(hwnd);
    }

    unsafe fn populate(&self, hwnd: HWND) -> windows::core::Result<()> {
        let button = WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
        self.create_button(hwnd, DEMO, button)?;
        self.create_button(hwnd, RESET, button)?;
        child(
            hwnd,
            w!("BUTTON"),
            self.label(Text("最小化到托盘", "Minimize to tray")),
            button,
            MINIMIZE,
        )?;
        child(
            hwnd,
            w!("BUTTON"),
            self.label(Text("暂停或恢复通知", "Pause or resume")),
            button,
            MUTE,
        )?;
        let undo = child(
            hwnd,
            w!("BUTTON"),
            self.label(Text("撤销", "Undo")),
            button,
            UNDO,
        )?;
        let _ = ShowWindow(undo, SW_HIDE);
        self.create_button(hwnd, UPDATES, button)?;
        for (id, label) in TABS.into_iter().zip(Page::LABELS) {
            child(hwnd, w!("BUTTON"), self.label(label), button, id)?;
        }
        let initial = if self.controller.is_invalid() {
            Page::General
        } else {
            LAST_PAGE.get()
        };
        let (initial, host) = match self.create_page(hwnd, initial) {
            Ok(host) => (initial, host),
            Err(_) if initial != Page::General => {
                (Page::General, self.create_page(hwnd, Page::General)?)
            }
            Err(error) => return Err(error),
        };
        self.attach_page(hwnd, host, initial);
        self.finish_motion();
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
        if let Ok(reset) = GetDlgItem(hwnd, RESET as i32) {
            let _ = ShowWindow(
                reset,
                if page == Page::Appearance {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
        }
        let _ = InvalidateRect(hwnd, Some(&self.area(170, 518, 326, 40)), false);
        self.values(hwnd, self.config.get(), None);
        self.update_access_button(hwnd);
        self.update_reposition_button(hwnd);
        self.update_rule_buttons(hwnd);
    }

    unsafe fn populate_page(&self, host: HWND, page: Page) -> windows::core::Result<()> {
        let config = self.config.get();
        let button = WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
        match page {
            Page::General => {
                self.create_choice(host, 2, config.anchor as usize)?;
                self.create_button(host, REPOSITION, button)?;
                child(
                    host,
                    w!("BUTTON"),
                    &self.hide_body_label(),
                    button,
                    HIDE_BODY,
                )?;
                self.create_choice(host, 3, self.language.get() as usize)?;
                self.create_choice(host, 4, 0)?;
                self.create_choice(host, 6, usize::from(self.card_options.get().sound_off))?;
                child(
                    host,
                    w!("BUTTON"),
                    self.label(self.status.get()),
                    button,
                    STATUS,
                )?;
                self.create_button(host, SYSTEM_NOTIFICATIONS, button)?;
                child(host, w!("BUTTON"), "", button, ACCESS)?;
                let startup = child(host, w!("BUTTON"), &self.startup_label(), button, STARTUP)?;
                let _ = EnableWindow(startup, startup_available(self.startup.get()));
            }
            Page::Appearance => {
                child(
                    host,
                    w!("STATIC"),
                    self.label(Text("实时预览", "Live preview")),
                    WS_CLIPSIBLINGS | WINDOW_STYLE(SS_OWNERDRAW.0 | SS_NOTIFY.0),
                    PREVIEW_SURFACE,
                )?;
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
                self.create_choice(host, 5, self.card_options.get().limit - 1)?;
            }
            Page::Special => {
                child(
                    host,
                    w!("BUTTON"),
                    self.label(Text("添加应用", "Add app")),
                    button,
                    SOURCE_OPEN,
                )?;
                child(
                    host,
                    w!("BUTTON"),
                    self.label(Text("取消", "Cancel")),
                    button,
                    SOURCE_CANCEL,
                )?;
                let input = child(
                    host,
                    w!("EDIT"),
                    "",
                    WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                    SOURCE_INPUT,
                )?;
                SendMessageW(input, EM_SETLIMITTEXT, WPARAM(80), LPARAM(0));
                let cue = wide(self.label(design::SOURCE_INPUT));
                SendMessageW(
                    input,
                    EM_SETCUEBANNER,
                    WPARAM(1),
                    LPARAM(cue.as_ptr() as isize),
                );
                self.create_button(host, SOURCE_ADD, button)?;
                self.create_button(host, SOURCE_LAST, button)?;
                for id in RULE_ROW..=RULE_LAST {
                    child(host, w!("BUTTON"), "", button, id)?;
                }
                for (id, label) in [(PREVIOUS, "‹"), (NEXT, "›")] {
                    child(host, w!("BUTTON"), label, button, id)?;
                }
                for (index, (label, _)) in PRESETS.into_iter().enumerate() {
                    child(host, w!("BUTTON"), label, button, PRESET + index as u16)?;
                }
                for id in SOURCE_ACTIONS {
                    child(host, w!("BUTTON"), "", button, id)?;
                }
                child(
                    host,
                    w!("STATIC"),
                    "",
                    WINDOW_STYLE(SS_CENTERIMAGE.0),
                    SOURCE_FEEDBACK,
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
        let label = BUTTON_LABELS
            .iter()
            .find(|&&(button, _)| button == id)
            .map(|&(_, label)| label)
            .expect("settings button is labelled");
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
        let (min, max, step) = match index {
            0 => (220.min(value), 340.max(value), 2),
            2 => (60.min(value), max, 1),
            _ => (min, max, 10),
        };
        let track = child(
            host,
            TRACKBAR_CLASSW,
            title,
            WS_TABSTOP | WINDOW_STYLE(TBS_NOTICKS),
            TRACK[index],
        )?;
        SendMessageW(track, TBM_SETRANGEMIN, WPARAM(0), LPARAM(min as isize));
        SendMessageW(track, TBM_SETRANGEMAX, WPARAM(0), LPARAM(max as isize));
        SendMessageW(track, TBM_SETLINESIZE, WPARAM(0), LPARAM(step));
        SendMessageW(track, TBM_SETPAGESIZE, WPARAM(0), LPARAM(step.max(5)));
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
        // The native dropdown list has its own window and cursor.
        let mut info = COMBOBOXINFO {
            cbSize: size_of::<COMBOBOXINFO>() as u32,
            ..Default::default()
        };
        if GetComboBoxInfo(combo, &mut info).is_ok() && !info.hwndList.is_invalid() {
            let _ = SetWindowSubclass(info.hwndList, Some(action_cursor_proc), 1, 0);
        }
        Ok(())
    }

    unsafe fn show_page(&self, hwnd: HWND, page: Page) {
        let old_page = self.page.get();
        if old_page == page {
            return;
        }
        let Ok(old_host) = GetDlgItem(hwnd, PAGE_HOST) else {
            return;
        };
        let cached = self.cached_page(hwnd, page);
        let host = match cached {
            Some(host) => host,
            None => match self.create_page(hwnd, page) {
                Ok(host) => host,
                Err(_) => return,
            },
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
        self.clear_undo(hwnd);
        if !matches!(self.hover.get().target, HoverTarget::Button(id) if TABS.contains(&id)) {
            self.set_hover(hwnd, HoverTarget::None);
        }
        let _ = KillTimer(hwnd, RULE_TIMER);
        self.rule_rows.borrow_mut().clear();
        self.selected_rule.set(None);
        self.rule_page.set(0);
        self.composing.set(false);
        let _ = KillTimer(hwnd, STACK_TIMER);
        self.preview_motion.set(Default::default());
        self.preview_extra.set(0);
        self.preview_running.set(false);
        self.segment_motion.set([None; CHOICES.len()]);
        self.switch_motion.set([None; 2]);
        SetWindowLongPtrW(old_host, GWLP_ID, 0);
        self.attach_page(hwnd, host, page);
        // Chinese headings have the same width. The English labels move the
        // status control, so repaint its previous and new bounds in that case.
        if self.language.get() == Language::English {
            self.layout_header(hwnd, false);
        }
        let mut bounds = RECT::default();
        let needs_layout =
            cached.is_none() || GetClientRect(host, &mut bounds).is_err() || bounds.right == 0;
        if needs_layout {
            self.place_page(hwnd, false);
        }
        if cached.is_some() {
            // The controller may have changed permission or startup state
            // while this host was outside the active control lookup.
            match page {
                Page::General => {
                    self.set_item_text(hwnd, STATUS, self.status.get());
                    if let Ok(button) = GetDlgItem(host, STARTUP as i32) {
                        set_text(button, &self.startup_label());
                        let _ = EnableWindow(button, startup_available(self.startup.get()));
                    }
                }
                Page::Appearance if !needs_layout => self.layout_preview(host),
                Page::Appearance => {}
                Page::Special => {
                    for id in [SOURCE_INPUT, SOURCE_FEEDBACK] {
                        if let Ok(field) = GetDlgItem(host, id as i32) {
                            set_text(field, "");
                        }
                    }
                }
            }
        }
        if swap_pages(old_host, host).is_err() {
            let _ = ShowWindow(host, SW_SHOWNA);
            let _ = ShowWindow(old_host, SW_HIDE);
        }
        self.park_page(old_host, old_page);
        self.present_page(hwnd);
    }

    fn finish_motion(&self) {
        self.motion.set(None);
        let mut active = [0.0; 3];
        active[self.page.get() as usize] = 1.0;
        self.navigation.active.set(active);
    }

    unsafe fn invalidate_tabs(&self, hwnd: HWND) {
        let _ = RedrawWindow(
            hwnd,
            Some(&self.tabs_bounds()),
            None,
            RDW_INVALIDATE | RDW_NOERASE | RDW_NOCHILDREN,
        );
    }

    unsafe fn invalidate_updates(&self, hwnd: HWND) {
        if let Ok(button) = control(hwnd, UPDATES as i32) {
            scene::invalidate(button);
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
        self.advance_page(hwnd, now);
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
        if self.preview_running.get() {
            self.invalidate_preview(hwnd);
            self.preview_running
                .set(self.preview_motion.get().moving(now));
        }
        let segments_moving = self.step_segments(hwnd, now);
        let switches_moving = self.step_switches(hwnd, now);
        if !self.navigation.animate(hwnd, now)
            && self.motion.get().is_none()
            && !switches_moving
            && !segments_moving
            && !self.preview_running.get()
            && self.update_started.get().is_none()
            && hover.started.is_none()
        {
            let _ = KillTimer(hwnd, MOTION_TIMER);
            self.motion_timer.set(false);
        }
    }

    unsafe fn set_permission_open(&self, hwnd: HWND, open: bool) {
        if self.permission_open.replace(open) == open {
            return;
        }
        if self.page.get() != Page::General {
            self.release_pages(hwnd);
            return;
        }
        self.set_hover(hwnd, HoverTarget::None);
        self.update_access_button(hwnd);
        // Only the startup row follows the permission details. Moving every
        // combo here would remeasure and repaint all the native dropdowns.
        if let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) {
            if let Ok(startup) = GetDlgItem(host, STARTUP as i32) {
                let area = self.row_area(design::STARTUP_ROW, design::ROW_CONTROL_RECT);
                let _ = SetWindowPos(
                    startup,
                    None,
                    area.left - px(design::SIDEBAR_WIDTH, self.dpi.get()),
                    area.top - px(PAGE_TOP, self.dpi.get()),
                    0,
                    0,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOREDRAW,
                );
            }
            scene::invalidate(host);
        }
    }

    unsafe fn update_access_button(&self, hwnd: HWND) {
        let Ok(button) = control(hwnd, ACCESS as i32) else {
            return;
        };
        if let Some(label) = self.access.get().button() {
            set_text(button, self.label(label));
            if self.page.get() == Page::General && self.permission_open.get() {
                let _ = ShowWindow(button, SW_SHOWNA);
                scene::invalidate(button);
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
            scene::invalidate(combo);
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

    fn text_face(&self) -> PCWSTR {
        match self.language.get() {
            Language::Chinese => design::UI_TEXT_FACE,
            Language::English => design::UI_DISPLAY_FACE,
        }
    }

    unsafe fn layout_header(&self, hwnd: HWND, repaint: bool) {
        if let Ok(button) = GetDlgItem(hwnd, MUTE as i32) {
            let font = self.fonts.get()[2];
            let dc = GetDC(hwnd);
            let old = SelectObject(dc, font);
            let title: Vec<u16> = self
                .label(Page::LABELS[self.page.get() as usize])
                .encode_utf16()
                .collect();
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(dc, &title, &mut size);
            SelectObject(dc, old);
            ReleaseDC(hwnd, dc);
            let mut bounds = self.area(182, 13, 106, 28);
            let _ = OffsetRect(&mut bounds, size.cx, 0);
            place_control(button, bounds, self.fonts.get()[4], repaint);
        }
    }

    unsafe fn layout(&self, hwnd: HWND) {
        self.scene.borrow_mut().take();
        self.preview_cache.borrow_mut().take();
        // Hidden controls must never retain stale labels or deleted HFONTs.
        self.release_pages(hwnd);
        let dpi = self.dpi.get();
        // Reuse GDI fonts for drag steps that retain the same physical glyph heights.
        let key = (
            self.language.get(),
            [12, 13, 14, 15, design::HEADING_FONT].map(|v| px(v, dpi)),
        );
        let old_fonts = if self.font_key.replace(Some(key)) != Some(key) {
            Some(self.fonts.replace([
                ui_font(design::SETTINGS_FONT, dpi, 400, self.text_face()),
                ui_font(design::VALUE_FONT, dpi, 600, design::UI_DISPLAY_FACE),
                ui_font(design::HEADING_FONT, dpi, 600, self.text_face()),
                ui_font(14, dpi, 600, self.text_face()),
                ui_font(13, dpi, 400, self.text_face()),
                ui_font(12, dpi, 400, self.text_face()),
                ui_font(15, dpi, 600, design::UI_DISPLAY_FACE),
                ui_font(13, dpi, 600, self.text_face()),
            ]))
        } else {
            None
        };
        let fonts = self.fonts.get();
        let item = |id| control(hwnd, id as i32).unwrap_or_default();
        place_control(
            item(DEMO),
            self.design_area(design::SAMPLE_TEST_RECT),
            fonts[0],
            false,
        );
        place_control(
            item(UPDATES),
            self.design_area(design::UPDATE_RECT),
            fonts[0],
            false,
        );
        self.layout_header(hwnd, false);
        place_control(item(MINIMIZE), self.area(610, 13, 28, 28), fonts[4], false);
        place_control(item(RESET), self.area(172, 520, 128, 32), fonts[4], false);
        place_control(item(UNDO), self.area(400, 520, 92, 32), fonts[0], false);
        let [x, y, width, height] = design::TAB_RECT;
        for (index, id) in TABS.into_iter().enumerate() {
            place_control(
                item(id),
                self.area(x, y + index as i32 * design::TAB_STEP, width, height),
                fonts[0],
                false,
            );
        }
        if let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) {
            self.finish_motion();
            self.place_page(hwnd, false);
            let _ = ShowWindow(host, SW_SHOWNA);
        }

        if let Some(old_fonts) = old_fonts {
            for old in old_fonts {
                if !old.is_invalid() {
                    let _ = DeleteObject(old);
                }
            }
        }
        let _ = RedrawWindow(
            hwnd,
            None,
            None,
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_NOERASE,
        );
    }

    unsafe fn place_page(&self, hwnd: HWND, repaint: bool) {
        let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) else {
            return;
        };
        let repaint = repaint && IsWindowVisible(host).as_bool();
        let fonts = self.fonts.get();
        let scale = |value| px(value, self.dpi.get());
        let page_bounds = self.area(
            design::SIDEBAR_WIDTH,
            PAGE_TOP,
            design::WINDOW_WIDTH - design::SIDEBAR_WIDTH,
            PAGE_HEIGHT,
        );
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
            bounds.left -= page_bounds.left;
            bounds.right -= page_bounds.left;
            bounds.top -= page_bounds.top;
            bounds.bottom -= page_bounds.top;
            place_control(control, bounds, font, repaint);
        };
        if self.page.get() == Page::Appearance {
            self.layout_preview(host);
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
            if matches!(id, THEME | LANGUAGE) {
                combo_bounds[0] -= 48;
                combo_bounds[2] += 48;
            }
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
            place(combo, self.row_area(row, combo_bounds), fonts[4]);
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
            (REPOSITION, design::REPOSITION_ROW),
            (ACCESS, design::ACCESS_ROW),
            (STARTUP, design::STARTUP_ROW),
            (SYSTEM_NOTIFICATIONS, design::STATUS_ROW),
            (HIDE_BODY, design::HIDE_BODY_ROW),
        ] {
            if let Ok(control) = GetDlgItem(host, id as i32) {
                place(
                    control,
                    self.row_area(row, design::ROW_CONTROL_RECT),
                    fonts[0],
                );
            }
        }
        if self.page.get() == Page::Special {
            self.layout_sources(host);
        }
        if let Ok(status) = GetDlgItem(host, STATUS as i32) {
            place(
                status,
                self.row_area(design::STATUS_ROW, design::STATUS_RECT),
                fonts[5],
            );
        }
    }

    fn row_area(&self, row: i32, [x, y, width, height]: [i32; 4]) -> RECT {
        let [left, top, _, row_height] = design::ROW_RECT;
        let general = self.page.get() == Page::General;
        let skip_access =
            general && row > design::ACCESS_ROW && !self.row_visible(design::ACCESS_ROW);
        let skip_position =
            general && row > design::REPOSITION_ROW && !self.row_visible(design::REPOSITION_ROW);
        let position = row - i32::from(skip_access) - i32::from(skip_position);
        let group_gap = match self.page.get() {
            Page::Appearance => 132,
            Page::General => {
                24 + if row >= design::LANGUAGE_ROW {
                    design::GROUP_BREAK
                } else {
                    0
                }
            }
            Page::Special => 58,
        };
        self.area(
            left + x,
            top + position * (row_height + design::ROW_GAP) + group_gap + y,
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
            Page::General => design::STARTUP_ROW,
            Page::Appearance => design::DURATION_ROW,
            Page::Special => -1,
        }
    }

    fn row_visible(&self, row: i32) -> bool {
        if self.page.get() != Page::General {
            return true;
        }
        match row {
            design::ACCESS_ROW => self.permission_open.get(),
            design::REPOSITION_ROW => self.config.get().anchor == Anchor::Custom,
            _ => true,
        }
    }

    fn row_available(&self, row: i32) -> bool {
        self.page.get() != Page::General
            || row != design::STARTUP_ROW
            || startup_available(self.startup.get())
    }

    fn tabs_bounds(&self) -> RECT {
        let [x, y, width, height] = design::TAB_RECT;
        self.area(x, y, width, height + 2 * design::TAB_STEP)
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
        if (previous.anchor == Anchor::Custom) != (config.anchor == Anchor::Custom) {
            self.update_reposition_button(hwnd);
            self.place_page(hwnd, false);
            if let Ok(host) = GetDlgItem(hwnd, PAGE_HOST) {
                scene::invalidate(host);
            }
        }
        let was_dragging = self.dragging.replace(dragging);
        if previous == config && was_dragging == dragging {
            return;
        }
        self.values(hwnd, config, Some(previous));
        if !dragging {
            self.invalidate_preview(hwnd);
        }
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
        self.invalidate_preview(hwnd);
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
            1 if value % 10 == 0 => format!("{} {}", value / 10, self.label(design::SECONDS_UNIT)),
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
                scene::invalidate(control);
            }
        }
    }
}

unsafe fn control(panel: HWND, id: i32) -> windows::core::Result<HWND> {
    GetDlgItem(panel, id).or_else(|_| GetDlgItem(GetDlgItem(panel, PAGE_HOST)?, id))
}

unsafe fn swap_pages(old: HWND, new: HWND) -> windows::core::Result<()> {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOREDRAW;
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
    if matches!(id, LANGUAGE | DISPLAY | POSITION | SOUND) {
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
        smooth::release();
        unsafe {
            for font in self.fonts.get() {
                let _ = DeleteObject(font);
            }
        }
    }
}

// Handle the cursor on the control itself, including buttons nested in page hosts.
unsafe extern "system" fn action_cursor_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_SETCURSOR if super::hand_cursor(hwnd, wparam, lparam) => return LRESULT(1),
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(action_cursor_proc), subclass);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

unsafe fn child(
    parent: HWND,
    class: PCWSTR,
    title: &str,
    style: WINDOW_STYLE,
    id: u16,
) -> windows::core::Result<HWND> {
    let title = wide(title);
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class,
        PCWSTR(title.as_ptr()),
        WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | style,
        0,
        0,
        0,
        0,
        parent,
        HMENU(id as usize as *mut _),
        instance(),
        None,
    )?;
    if id != SOURCE_INPUT && !SetWindowSubclass(hwnd, Some(scene::input), 2, 0).as_bool() {
        let _ = DestroyWindow(hwnd);
        return Err(windows::core::Error::from_win32());
    }
    // Buttons, sliders and choices are tab stops. The sender editor keeps its I-beam.
    if style.contains(WS_TABSTOP) && id != SOURCE_INPUT {
        let _ = SetWindowSubclass(hwnd, Some(action_cursor_proc), 1, 0);
    }
    Ok(hwnd)
}

fn options(id: u16) -> &'static [Text] {
    match id {
        THEME => THEMES,
        DENSITY => DENSITIES,
        LANGUAGE => LANGUAGES,
        POSITION => POSITIONS,
        STACK => &[Text("1", "1"), Text("2", "2"), Text("3", "3")],
        SOUND => &[design::THEME_SYSTEM, design::SOUND_OFF],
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
        ACCESS => design::ACCESS_ROW,
        STATUS | SYSTEM_NOTIFICATIONS => design::STATUS_ROW,
        REPOSITION => design::REPOSITION_ROW,
        HIDE_BODY => design::HIDE_BODY_ROW,
        SOURCE_INPUT | SOURCE_ADD | SOURCE_LAST => design::SOURCE_INPUT_ROW,
        SOURCE_HIDE | SOURCE_MUTE | SOURCE_BLOCK | SOURCE_REMOVE => design::SOURCE_ACTION_ROW,
        SOURCE_FEEDBACK => design::SOURCE_FEEDBACK_ROW,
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

unsafe extern "system" fn slider_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_CAPTURECHANGED => {
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
            scene::invalidate(hwnd);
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

unsafe extern "system" fn combo_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    let id = GetDlgCtrlID(hwnd) as u16;
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if matches!(id, POSITION | DISPLAY) => {
            // A double-click may still need to close a menu, but must never reopen it.
            if msg == WM_LBUTTONDOWN || dropdown::is_open(hwnd) {
                dropdown::toggle_choice(hwnd, id);
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN
            if matches!(id, POSITION | DISPLAY)
                && ((msg == WM_KEYDOWN
                    && (wparam.0 == VK_F4.0 as usize || wparam.0 == VK_SPACE.0 as usize))
                    || (msg == WM_SYSKEYDOWN
                        && (wparam.0 == VK_DOWN.0 as usize || wparam.0 == VK_UP.0 as usize))) =>
        {
            if lparam.0 & (1 << 30) == 0 {
                dropdown::toggle_choice(hwnd, id);
            }
            LRESULT(0)
        }
        WM_CHAR if matches!(id, POSITION | DISPLAY) && wparam.0 == VK_SPACE.0 as usize => {
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if controls::segmented(id) => {
            controls::select(hwnd, id, lparam.0 as i16 as i32);
            LRESULT(0)
        }
        WM_SETFOCUS | WM_KILLFOCUS | CB_SETCURSEL => {
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
            scene::invalidate(hwnd);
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

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

pub(super) unsafe fn fill(dc: HDC, bounds: RECT, diameter: i32, color: u32) {
    if diameter > 0 && smooth::rounded(dc, bounds, diameter, 0, color) {
        return;
    }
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

// Keep a small keyboard cue inside the button without outlining its perimeter.
unsafe fn draw_focus(f: Frame, bounds: RECT, dpi: u32) {
    let middle = (bounds.left + bounds.right) / 2;
    let bottom = bounds.bottom - px(2, dpi);
    let half = px(5, dpi);
    let color = rgb(GetSysColor(COLOR_GRAYTEXT)).0;
    f.fill(
        rect(middle - half, bottom - px(2, dpi), middle + half, bottom),
        px(2, dpi),
        color,
    );
}

pub(super) unsafe fn text(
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

impl Panel {
    unsafe fn draw_list_item(&self, drawing: &DRAWITEMSTRUCT) {
        let palette = self.colors();
        let dc = drawing.hDC;
        let id = drawing.CtlID as u16;
        let bounds = drawing.rcItem;
        let dpi = self.dpi.get();
        let pressed = drawing.itemState.0 & ODS_SELECTED.0 != 0;
        match id {
            THEME | DENSITY | POSITION | LANGUAGE | DISPLAY | STACK | SOUND => {
                let (label_bounds, alignment) = match id {
                    POSITION | DISPLAY => (dropdown::label_area(bounds, dpi), DT_CENTER),
                    LANGUAGE => (bounds, DT_CENTER),
                    _ => (
                        RECT {
                            left: bounds.left + px(10, dpi),
                            ..bounds
                        },
                        DT_LEFT,
                    ),
                };
                let display_label: String;
                let label: &str = if id == DISPLAY && drawing.itemData != 0 {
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
                    self.fonts.get()[4],
                    label,
                    label_bounds,
                    palette.control_text,
                    alignment | DT_END_ELLIPSIS,
                );
            }
            _ => {}
        }
    }
}
