use std::{cell::Cell, io::Write, mem::size_of, path::Path};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
            },
            Gdi::*,
        },
        UI::{
            Controls::*,
            HiDpi::*,
            Input::KeyboardAndMouse::{EnableWindow, GetCapture, GetFocus, SetFocus},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

use super::{
    instance, listener::Notice, position_picker, render, startup, wide, CHANGED, CHECK_UPDATES,
    CLOSED_SETTINGS, OPEN_SYSTEM_NOTIFICATIONS, POSITION_PICKED, REQUEST_ACCESS, SEND_DEMO,
    TOGGLE_STARTUP,
};
use crate::core::{px, Anchor, Config, Placement, Point, Theme};
pub use crate::design::PREVIEW_STATUS;
use crate::design::{self, Palette};

pub const CLASS: PCWSTR = w!("GMsg.Settings");
const HEIGHT_TRACK: u16 = 106;
const AUTO_HEIGHT: u16 = 108;
const TRACK: [u16; 4] = [100, 101, HEIGHT_TRACK, 102];
const VALUE: [u16; 4] = [103, 104, 107, 105];
const DENSITY: u16 = 110;
const POSITION: u16 = 111;
const REPOSITION: u16 = 112;
const THEME: u16 = 113;
const ACCESS: u16 = 120;
const DEMO: u16 = 121;
const STATUS: u16 = 122;
const STARTUP: u16 = 123;
const UPDATES: u16 = 124;
const SYSTEM_NOTIFICATIONS: u16 = 125;
const TABS: [u16; 3] = [130, 131, 132];
const TBM_GETPOS: u32 = WM_USER;
const PREVIEW_TIMER: usize = 1;
const PREVIEW_INTERVAL_MS: u32 = 16;

const THEMES: &[&str] = &[
    design::THEME_SYSTEM,
    design::THEME_LIGHT,
    design::THEME_DARK,
];
const CHOICES: [u16; 3] = [THEME, DENSITY, POSITION];
const DENSITIES: &[&str] = &[design::DOUBLE_LABEL, design::SINGLE_LABEL];
const POSITIONS: &[&str] = &[
    design::BOTTOM_RIGHT,
    design::BOTTOM_LEFT,
    design::TOP_RIGHT,
    design::TOP_LEFT,
    design::TOP_CENTER,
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
    const LABELS: [&str; 3] = [
        design::GENERAL_LABEL,
        design::APPEARANCE_LABEL,
        design::GMSG_LABEL,
    ];
}

const SLIDER_PAGES: [Page; 4] = [
    Page::Appearance,
    Page::General,
    Page::Appearance,
    Page::Appearance,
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
    pub fn status(self) -> &'static str {
        match self {
            Self::Preview => PREVIEW_STATUS,
            Self::Connected => design::CONNECTED_STATUS,
            Self::NeedsConsent => design::CONSENT_STATUS,
            Self::Denied => design::DENIED_STATUS,
            Self::Waiting => design::WAITING_STATUS,
            Self::Retry => design::RETRY_STATUS,
        }
    }

    fn button(self) -> Option<&'static str> {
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

struct Panel {
    controller: HWND,
    dpi: Cell<u32>,
    fonts: Cell<[HFONT; 3]>,
    surface_brushes: Cell<[HBRUSH; 2]>,
    light: Cell<bool>,
    page: Cell<Page>,
    picker: Cell<HWND>,
    custom_position: Cell<Option<Point>>,
    slider_labels: [HWND; 4],
    choice_labels: [HWND; 3],
    access_status_visible: Cell<bool>,
    access: Cell<Access>,
    startup: Cell<startup::State>,
    config: Cell<Config>,
    dragging: Cell<bool>,
    preview_timer: Cell<bool>,
    pending_preview: Cell<Option<Config>>,
}

struct Initial {
    controller: HWND,
    config: Config,
    custom_position: Option<Point>,
    light: bool,
    status: &'static str,
    access: Access,
    startup: startup::State,
}

pub fn show(
    controller: HWND,
    config: Config,
    custom_position: Option<Point>,
    light: bool,
    status: &'static str,
    access: Access,
    startup: startup::State,
) -> windows::core::Result<HWND> {
    unsafe {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        let _ = InitCommonControlsEx(&controls);
        let initial = Initial {
            controller,
            config,
            custom_position,
            light,
            status,
            access,
            startup,
        };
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
    let panel = show(
        HWND::default(),
        defaults,
        None,
        false,
        PREVIEW_STATUS,
        Access::Preview,
        startup::State::Unavailable,
    )?;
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
        let slider = GetDlgItem(panel, TRACK[0] as i32)?;
        let mut slider_origin = POINT::default();
        ClientToScreen(slider, &mut slider_origin).ok()?;
        let sample = Notice::sample(0);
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
            GetWindowRect(GetDlgItem(panel, id as i32)?, &mut bounds)?;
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
        set_status(panel, PREVIEW_STATUS, Access::Preview);
        set_startup(panel, startup::State::Unavailable);

        select(Page::Appearance);
        let density = GetDlgItem(panel, DENSITY as i32)?;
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
        if let (Some(panel), Ok(button)) = (panel.as_ref(), GetDlgItem(window, STARTUP as i32)) {
            panel.startup.set(state);
            let label = wide(state.label());
            let _ = SetWindowTextW(button, PCWSTR(label.as_ptr()));
            let _ = EnableWindow(button, startup_available(state));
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

pub fn set_status(window: HWND, text: &str, access: Access) {
    unsafe {
        if let Ok(label) = GetDlgItem(window, STATUS as i32) {
            let value = wide(text);
            let _ = SetWindowTextW(label, PCWSTR(value.as_ptr()));
        }
        let panel = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Panel;
        if let Some(panel) = panel.as_ref() {
            panel.access_status_visible.set(text == access.status());
            if panel.access.replace(access) != access {
                panel.update_access_button(window);
            }
            let _ = InvalidateRect(
                window,
                Some(&panel.design_area(design::STATUS_DOT_RECT)),
                false,
            );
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
            for brush in panel
                .surface_brushes
                .replace(surface_brushes(panel.colors()))
            {
                let _ = DeleteObject(brush);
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
        let mut panel = Box::new(Panel {
            controller: initial.controller,
            dpi: Cell::new(GetDpiForWindow(hwnd).max(96)),
            fonts: Cell::new([HFONT::default(); 3]),
            surface_brushes: Cell::new(surface_brushes(design::palette(initial.light))),
            light: Cell::new(initial.light),
            page: Cell::new(Page::General),
            picker: Cell::new(HWND::default()),
            custom_position: Cell::new(initial.custom_position),
            slider_labels: [HWND::default(); 4],
            choice_labels: [HWND::default(); 3],
            access_status_visible: Cell::new(initial.status == initial.access.status()),
            access: Cell::new(initial.access),
            startup: Cell::new(initial.startup),
            config: Cell::new(initial.config),
            dragging: Cell::new(false),
            preview_timer: Cell::new(false),
            pending_preview: Cell::new(None),
        });
        if panel.populate(hwnd, initial).is_err() {
            return LRESULT(-1);
        }
        panel.set_title_bar(hwnd);
        panel.layout(hwnd, None);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(panel) as isize);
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
            let palette = panel.colors();
            let color = if VALUE.contains(&id) {
                palette.text
            } else {
                palette.muted
            };
            let (background, brush_index) = if id == STATUS {
                (palette.notice_surface, 1)
            } else {
                (palette.surface, 0)
            };
            let _ = SetTextColor(dc, rgb(color));
            let _ = SetBkColor(dc, rgb(background));
            return LRESULT(panel.surface_brushes.get()[brush_index].0 as isize);
        }
        WM_TIMER if wparam.0 == PREVIEW_TIMER => {
            let _ = KillTimer(hwnd, PREVIEW_TIMER);
            panel.preview_timer.set(false);
            if let Some(config) = panel.pending_preview.take() {
                panel.preview(hwnd, config);
            }
        }
        WM_DRAWITEM => {
            let drawing = &*(lparam.0 as *const DRAWITEMSTRUCT);
            panel.draw_item(drawing);
            return LRESULT(1);
        }
        WM_HSCROLL => {
            let source = HWND(lparam.0 as *mut _);
            let id = GetDlgCtrlID(source) as u16;
            if !source.is_invalid() && TRACK.contains(&id) {
                let event = (wparam.0 & 0xffff) as u32;
                let dragging = event != TB_ENDTRACK
                    && (event == TB_THUMBTRACK
                        || event == TB_THUMBPOSITION
                        || GetCapture() == source);
                panel.changed(hwnd, id, dragging);
            }
        }
        POSITION_PICKED => {
            if let Ok(combo) = GetDlgItem(hwnd, POSITION as i32) {
                panel.custom_position.set(Some(Point {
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
                panel.changed(hwnd, POSITION, false);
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
                THEME | DENSITY | POSITION => {
                    if let Ok(combo) = GetDlgItem(hwnd, id as i32) {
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
                        panel.changed(hwnd, id, false);
                    }
                }
                REPOSITION if event == BN_CLICKED => panel.pick_position(hwnd),
                AUTO_HEIGHT if event == BN_CLICKED => panel.changed(hwnd, id, false),
                ACCESS if event == BN_CLICKED => {
                    let _ = PostMessageW(panel.controller, REQUEST_ACCESS, WPARAM(0), LPARAM(0));
                }
                DEMO if event == BN_CLICKED => {
                    let _ = PostMessageW(panel.controller, SEND_DEMO, WPARAM(0), LPARAM(0));
                }
                STARTUP | UPDATES | SYSTEM_NOTIFICATIONS if event == BN_CLICKED => {
                    let command = match id {
                        STARTUP => TOGGLE_STARTUP,
                        SYSTEM_NOTIFICATIONS => OPEN_SYSTEM_NOTIFICATIONS,
                        _ => CHECK_UPDATES,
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

impl Panel {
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
            (DWMWA_CAPTION_COLOR, palette.banner),
            (DWMWA_TEXT_COLOR, palette.text),
            (DWMWA_BORDER_COLOR, palette.edge),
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

    unsafe fn populate(&mut self, hwnd: HWND, initial: &Initial) -> windows::core::Result<()> {
        let config = initial.config;
        let button = WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
        for (id, label) in TABS.into_iter().zip(Page::LABELS) {
            child(hwnd, w!("BUTTON"), label, button, id)?;
        }
        for (index, (title, min, max, value)) in [
            (
                design::WIDTH_LABEL,
                design::MIN_WIDTH,
                design::MAX_WIDTH,
                config.width,
            ),
            (
                design::DURATION_LABEL,
                design::MIN_DURATION,
                design::MAX_DURATION,
                config.duration_tenths,
            ),
            (
                design::HEIGHT_LABEL,
                config.min_height(),
                design::MAX_HEIGHT,
                config.height(),
            ),
            (
                design::OPACITY_LABEL,
                design::MIN_OPACITY,
                design::MAX_OPACITY,
                config.opacity,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.slider_labels[index] = child(hwnd, w!("STATIC"), title, WINDOW_STYLE(0), 0)?;
            let track = child(
                hwnd,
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
            child(hwnd, w!("STATIC"), "", WINDOW_STYLE(0), VALUE[index])?;
        }
        let combo_style = WS_TABSTOP
            | WS_VSCROLL
            | WINDOW_STYLE((CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32);
        for (index, (id, label, options, selected)) in [
            (THEME, design::THEME_LABEL, THEMES, config.theme as usize),
            (
                DENSITY,
                design::DENSITY_LABEL,
                DENSITIES,
                usize::from(config.single),
            ),
            (
                POSITION,
                design::POSITION_LABEL,
                POSITIONS,
                config.anchor as usize,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.choice_labels[index] = child(hwnd, w!("STATIC"), label, WINDOW_STYLE(0), 0)?;
            let combo = child(hwnd, w!("COMBOBOX"), "", combo_style, id)?;
            for option in options {
                let option = wide(option);
                SendMessageW(
                    combo,
                    CB_ADDSTRING,
                    WPARAM(0),
                    LPARAM(option.as_ptr() as isize),
                );
            }
            SendMessageW(combo, CB_SETCURSEL, WPARAM(selected), LPARAM(0));
            let _ = SetWindowSubclass(combo, Some(combo_proc), 1, id as usize);
        }
        child(hwnd, w!("BUTTON"), design::DEMO_LABEL, button, DEMO)?;
        let auto_height = child(
            hwnd,
            w!("BUTTON"),
            design::AUTO_HEIGHT_LABEL,
            button,
            AUTO_HEIGHT,
        )?;
        let _ = EnableWindow(auto_height, config.card_height.is_some());
        child(
            hwnd,
            w!("BUTTON"),
            design::REPOSITION_LABEL,
            button,
            REPOSITION,
        )?;
        child(hwnd, w!("BUTTON"), "", button, ACCESS)?;
        child(hwnd, w!("STATIC"), initial.status, WINDOW_STYLE(0), STATUS)?;
        let startup = child(hwnd, w!("BUTTON"), initial.startup.label(), button, STARTUP)?;
        let _ = EnableWindow(startup, startup_available(initial.startup));
        child(
            hwnd,
            w!("BUTTON"),
            design::SYSTEM_NOTIFICATIONS_LABEL,
            button,
            SYSTEM_NOTIFICATIONS,
        )?;
        child(hwnd, w!("BUTTON"), design::UPDATES_LABEL, button, UPDATES)?;
        self.values(hwnd, config, None);
        self.show_page(hwnd, Page::General);
        Ok(())
    }

    unsafe fn show_page(&self, hwnd: HWND, page: Page) {
        self.page.set(page);
        let show = |handle, visible| {
            let _ = ShowWindow(handle, if visible { SW_SHOWNA } else { SW_HIDE });
        };
        for (index, slider_page) in SLIDER_PAGES.into_iter().enumerate() {
            show(self.slider_labels[index], page == slider_page);
            for id in [TRACK[index], VALUE[index]] {
                if let Ok(control) = GetDlgItem(hwnd, id as i32) {
                    show(control, page == slider_page);
                }
            }
        }
        for label in self.choice_labels {
            show(label, page == Page::Appearance);
        }
        for (ids, owner) in [
            (
                &[THEME, DENSITY, POSITION, AUTO_HEIGHT][..],
                Page::Appearance,
            ),
            (
                &[STATUS, STARTUP, SYSTEM_NOTIFICATIONS, UPDATES][..],
                Page::General,
            ),
            (&[DEMO][..], Page::Special),
        ] {
            for &id in ids {
                if let Ok(control) = GetDlgItem(hwnd, id as i32) {
                    show(control, page == owner);
                }
            }
        }
        self.update_access_button(hwnd);
        self.update_reposition_button(hwnd);
        let focus = GetFocus();
        if IsChild(hwnd, focus).as_bool() && !IsWindowVisible(focus).as_bool() {
            if let Ok(tab) = GetDlgItem(hwnd, TABS[page as usize] as i32) {
                let _ = SetFocus(tab);
            }
        }
        for id in TABS {
            if let Ok(tab) = GetDlgItem(hwnd, id as i32) {
                let _ = InvalidateRect(tab, None, false);
            }
        }
        let _ = InvalidateRect(hwnd, None, false);
    }

    unsafe fn update_access_button(&self, hwnd: HWND) {
        let Ok(button) = GetDlgItem(hwnd, ACCESS as i32) else {
            return;
        };
        if let Some(label) = self.access.get().button() {
            let label = wide(label);
            let _ = SetWindowTextW(button, PCWSTR(label.as_ptr()));
            if self.page.get() == Page::General {
                let _ = ShowWindow(button, SW_SHOWNA);
                let _ = InvalidateRect(button, None, false);
                return;
            }
        }
        if self.page.get() == Page::General && GetFocus() == button {
            if let Ok(system) = GetDlgItem(hwnd, SYSTEM_NOTIFICATIONS as i32) {
                let _ = SetFocus(system);
            }
        }
        let _ = ShowWindow(button, SW_HIDE);
    }

    unsafe fn update_reposition_button(&self, hwnd: HWND) {
        if let Ok(button) = GetDlgItem(hwnd, REPOSITION as i32) {
            let show =
                self.page.get() == Page::Appearance && self.config.get().anchor == Anchor::Custom;
            let _ = ShowWindow(button, if show { SW_SHOWNA } else { SW_HIDE });
        }
    }

    unsafe fn pick_position(&self, hwnd: HWND) {
        // Commit the dropdown selection only after a desktop click, so Esc preserves it.
        if let Ok(combo) = GetDlgItem(hwnd, POSITION as i32) {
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
            self.custom_position.get(),
            self.light.get(),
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

    unsafe fn layout(&self, hwnd: HWND, suggested: Option<&RECT>) {
        let scale = |value| px(value, self.dpi.get());
        let font = |size, weight, face| {
            CreateFontW(
                -scale(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                0,
                0,
                5,
                0,
                face,
            )
        };
        let fonts = [
            font(design::SETTINGS_FONT, 400, w!("Microsoft YaHei UI")),
            font(design::VALUE_FONT, 600, w!("Segoe UI Variable Display")),
            font(design::HEADING_FONT, 600, w!("Microsoft YaHei UI")),
        ];
        let old_fonts = self.fonts.replace(fonts);
        let place = |control: HWND, bounds: RECT, font: HFONT| {
            SendMessageW(control, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(0));
            let _ = MoveWindow(
                control,
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                true,
            );
        };
        let item = |id| GetDlgItem(hwnd, id as i32).unwrap_or_default();
        let [x, y, width, height] = design::TAB_RECT;
        for (index, id) in TABS.into_iter().enumerate() {
            place(
                item(id),
                self.area(x + index as i32 * design::TAB_STEP, y, width, height),
                fonts[0],
            );
        }
        for index in 0..TRACK.len() {
            let [left, top, _, _] = tile_bounds(index);
            let tile_area =
                |[x, y, width, height]: [i32; 4]| self.area(left + x, top + y, width, height);
            place(
                self.slider_labels[index],
                tile_area(if TRACK[index] == HEIGHT_TRACK {
                    design::HEIGHT_TILE_LABEL_RECT
                } else {
                    design::TILE_LABEL_RECT
                }),
                fonts[0],
            );
            place(
                item(VALUE[index]),
                tile_area(design::TILE_VALUE_RECT),
                fonts[1],
            );
            place(
                item(TRACK[index]),
                tile_area(if SLIDER_PAGES[index] == Page::Appearance {
                    design::APPEARANCE_TILE_TRACK_RECT
                } else {
                    design::TILE_TRACK_RECT
                }),
                fonts[0],
            );
        }
        let [left, top, _, _] = tile_bounds(2);
        let [x, y, width, height] = design::AUTO_HEIGHT_RECT;
        place(
            item(AUTO_HEIGHT),
            self.area(left + x, top + y, width, height),
            fonts[0],
        );
        for (index, id) in CHOICES.into_iter().enumerate() {
            let choice_area = |[x, y, width, height]: [i32; 4]| {
                self.area(x + index as i32 * design::CHOICE_STEP, y, width, height)
            };
            place(
                self.choice_labels[index],
                choice_area(design::CHOICE_LABEL_RECT),
                fonts[0],
            );
            let combo = item(id);
            SendMessageW(
                combo,
                CB_SETITEMHEIGHT,
                WPARAM(usize::MAX),
                LPARAM(scale(design::SELECT_ROW_HEIGHT) as isize),
            );
            SendMessageW(
                combo,
                CB_SETITEMHEIGHT,
                WPARAM(0),
                LPARAM(scale(design::SELECT_ROW_HEIGHT + 1) as isize),
            );
            place(combo, choice_area(design::SELECT_RECT), fonts[0]);
        }
        for (id, bounds) in [
            (STATUS, design::STATUS_RECT),
            (DEMO, design::DEMO_RECT),
            (REPOSITION, design::REPOSITION_RECT),
            (ACCESS, design::ACCESS_RECT),
            (STARTUP, design::STARTUP_RECT),
            (SYSTEM_NOTIFICATIONS, design::SYSTEM_NOTIFICATIONS_RECT),
            (UPDATES, design::UPDATES_RECT),
        ] {
            place(item(id), self.design_area(bounds), fonts[0]);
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
            self.area(0, 0, design::WINDOW_WIDTH, design::HEADING_BAND_HEIGHT),
            0,
            palette.banner,
        );
        fill(
            dc,
            self.design_area(design::HEADING_ICON_RECT),
            scale(25),
            palette.selection,
        );
        fill(dc, self.area(34, 35, 22, 17), scale(5), palette.blue);
        fill(dc, self.area(39, 39, 12, 2), scale(2), palette.primary_text);
        fill(dc, self.area(39, 45, 8, 2), scale(2), palette.primary_text);
        text(
            dc,
            self.fonts.get()[2],
            design::HEADING,
            self.design_area(design::HEADING_RECT),
            palette.text,
            DT_LEFT,
        );
        let page = self.page.get();
        for (index, slider_page) in SLIDER_PAGES.into_iter().enumerate() {
            if page == slider_page {
                self.surface(dc, tile_bounds(index), palette.surface);
            }
        }
        match page {
            Page::General => {
                self.section(
                    dc,
                    design::APP_SECTION_RECT,
                    design::APP_HEADING_RECT,
                    design::APP_SECTION_LABEL,
                    palette.surface,
                );
                self.section(
                    dc,
                    design::NOTIFICATION_SECTION_RECT,
                    design::NOTIFICATION_HEADING_RECT,
                    design::NOTIFICATION_SECTION_LABEL,
                    palette.notice_surface,
                );
                fill(
                    dc,
                    self.design_area(design::STATUS_DOT_RECT),
                    scale(10),
                    self.access
                        .get()
                        .indicator(self.access_status_visible.get(), palette),
                );
            }
            Page::Appearance => {
                self.surface(dc, design::CHOICE_GROUP_RECT, palette.surface);
            }
            Page::Special => self.section(
                dc,
                design::SAMPLE_SECTION_RECT,
                design::SAMPLE_HEADING_RECT,
                design::SAMPLE_SECTION_LABEL,
                palette.surface,
            ),
        }
        fill(dc, self.design_area(design::DIVIDER_RECT), 0, palette.edge);
        text(
            dc,
            self.fonts.get()[0],
            concat!("v", env!("CARGO_PKG_VERSION")),
            self.design_area(design::VERSION_RECT),
            palette.muted,
            DT_RIGHT,
        );
    }

    unsafe fn section(
        &self,
        dc: HDC,
        bounds: [i32; 4],
        heading: [i32; 4],
        label: &str,
        background: u32,
    ) {
        self.surface(dc, bounds, background);
        text(
            dc,
            self.fonts.get()[0],
            label,
            self.design_area(heading),
            self.colors().text,
            DT_LEFT,
        );
    }

    unsafe fn surface(&self, dc: HDC, [x, y, width, height]: [i32; 4], background: u32) {
        let palette = self.colors();
        fill(
            dc,
            self.area(x, y, width, height),
            px(25, self.dpi.get()),
            palette.edge,
        );
        fill(
            dc,
            self.area(x + 1, y + 1, width - 2, height - 2),
            px(23, self.dpi.get()),
            background,
        );
    }

    unsafe fn draw_startup(&self, drawing: &DRAWITEMSTRUCT, focused: bool) {
        let palette = self.colors();
        let dc = drawing.hDC;
        let bounds = drawing.rcItem;
        let dpi = self.dpi.get();
        let sx = |value| px(value, dpi);
        let middle = bounds.bottom / 2;
        let state = self.startup.get();
        let enabled = state == startup::State::On;
        let edge = if focused { palette.blue } else { palette.edge };
        fill(dc, bounds, 0, palette.surface);
        outline(dc, bounds, dpi, edge, palette.field);
        text(
            dc,
            self.fonts.get()[0],
            design::STARTUP_LABEL,
            rect(sx(12), 0, sx(77), bounds.bottom),
            palette.text,
            DT_LEFT,
        );
        let (left, right) = (sx(79), sx(111));
        let knob = sx(5);
        let center = if enabled { right - sx(8) } else { left + sx(8) };
        let managed = matches!(state, startup::State::Managed | startup::State::Checking);
        if !managed && startup_available(state) {
            fill(
                dc,
                rect(left, middle - sx(8), right, middle + sx(8)),
                sx(16),
                if enabled { palette.blue } else { palette.edge },
            );
            fill(
                dc,
                rect(center - knob, middle - knob, center + knob, middle + knob),
                knob * 2,
                if enabled {
                    palette.primary_text
                } else {
                    palette.surface
                },
            );
        }
        let status = match state {
            startup::State::On => "开",
            startup::State::Off => "关",
            startup::State::Managed => "系统管理",
            startup::State::Checking => "读取中",
            startup::State::Unavailable => "安装后可用",
        };
        text(
            dc,
            self.fonts.get()[0],
            status,
            rect(
                sx(if startup_available(state) && !managed {
                    116
                } else {
                    80
                }),
                0,
                bounds.right - sx(9),
                bounds.bottom,
            ),
            palette.muted,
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
            let edge = if focused || selected {
                palette.blue
            } else {
                palette.edge
            };
            fill(dc, bounds, 0, palette.background);
            outline(
                dc,
                bounds,
                dpi,
                edge,
                if selected {
                    palette.selection
                } else if pressed {
                    palette.pressed
                } else {
                    palette.field
                },
            );
            text(
                dc,
                self.fonts.get()[0],
                Page::LABELS[index],
                bounds,
                if selected {
                    palette.blue
                } else {
                    palette.muted
                },
                DT_CENTER,
            );
            return;
        }
        match drawing.CtlID as u16 {
            STARTUP => self.draw_startup(drawing, focused),
            DEMO | ACCESS | UPDATES | SYSTEM_NOTIFICATIONS | REPOSITION | AUTO_HEIGHT => {
                let id = drawing.CtlID as u16;
                let background = match id {
                    ACCESS | SYSTEM_NOTIFICATIONS => palette.notice_surface,
                    REPOSITION => palette.background,
                    _ => palette.surface,
                };
                fill(dc, bounds, 0, background);
                let primary = id == ACCESS;
                let label = match id {
                    DEMO => design::DEMO_LABEL,
                    AUTO_HEIGHT => design::AUTO_HEIGHT_LABEL,
                    REPOSITION => design::REPOSITION_LABEL,
                    SYSTEM_NOTIFICATIONS => design::SYSTEM_NOTIFICATIONS_LABEL,
                    UPDATES => design::UPDATES_LABEL,
                    _ => self.access.get().button().unwrap_or_default(),
                };
                let (fill_color, label_color) = match (primary, pressed) {
                    (true, true) => (palette.primary_pressed, palette.primary_text),
                    (true, false) => (palette.primary_fill, palette.primary_text),
                    (false, true) => (palette.pressed, palette.text),
                    _ if drawing.itemState.0 & ODS_DISABLED.0 != 0 => {
                        (palette.field, palette.muted)
                    }
                    _ => (palette.field, palette.text),
                };
                outline(
                    dc,
                    bounds,
                    dpi,
                    if focused {
                        palette.blue
                    } else if primary {
                        fill_color
                    } else {
                        palette.edge
                    },
                    fill_color,
                );
                text(
                    dc,
                    self.fonts.get()[0],
                    label,
                    bounds,
                    label_color,
                    DT_CENTER,
                );
            }
            THEME | DENSITY | POSITION => {
                let options = options(drawing.CtlID as usize);
                let label = options.get(drawing.itemID as usize).copied().unwrap_or("");
                fill(
                    dc,
                    bounds,
                    0,
                    if pressed {
                        palette.selection
                    } else {
                        palette.surface
                    },
                );
                text(
                    dc,
                    self.fonts.get()[0],
                    label,
                    rect(
                        bounds.left + px(10, dpi),
                        bounds.top,
                        bounds.right,
                        bounds.bottom,
                    ),
                    palette.text,
                    DT_LEFT,
                );
            }
            _ => {}
        }
    }

    unsafe fn changed(&self, hwnd: HWND, source: u16, dragging: bool) {
        let position = |id, message| {
            let control = GetDlgItem(hwnd, id as i32).unwrap_or_default();
            SendMessageW(control, message, WPARAM(0), LPARAM(0)).0 as i32
        };
        let previous = self.config.get();
        let height = position(HEIGHT_TRACK, TBM_GETPOS);
        let card_height = match source {
            AUTO_HEIGHT => None,
            HEIGHT_TRACK if height != previous.height() => Config::decode_height(height as u32),
            _ => previous.card_height,
        };
        let config = Config {
            width: position(TRACK[0], TBM_GETPOS),
            card_height,
            duration_tenths: position(TRACK[1], TBM_GETPOS),
            opacity: position(TRACK[3], TBM_GETPOS),
            single: position(DENSITY, CB_GETCURSEL) == 1,
            anchor: Anchor::ALL
                .get(position(POSITION, CB_GETCURSEL) as usize)
                .copied()
                .unwrap_or(Anchor::BottomRight),
            theme: Theme::ALL
                .get(position(THEME, CB_GETCURSEL) as usize)
                .copied()
                .unwrap_or(Theme::System),
        };
        self.config.set(config);
        if previous.anchor != config.anchor {
            self.update_reposition_button(hwnd);
        }
        let was_dragging = self.dragging.replace(dragging);
        if previous == config && was_dragging == dragging {
            return;
        }
        if let Ok(track) = GetDlgItem(hwnd, HEIGHT_TRACK as i32) {
            if previous.single != config.single {
                SendMessageW(
                    track,
                    TBM_SETRANGEMIN,
                    WPARAM(0),
                    LPARAM(config.min_height() as isize),
                );
            }
            if source != HEIGHT_TRACK
                && (previous.height() != config.height() || previous.single != config.single)
            {
                SendMessageW(
                    track,
                    TBM_SETPOS,
                    WPARAM(1),
                    LPARAM(config.height() as isize),
                );
            }
            if previous.card_height.is_some() != config.card_height.is_some() {
                if let Ok(button) = GetDlgItem(hwnd, AUTO_HEIGHT as i32) {
                    if config.card_height.is_none() && GetFocus() == button {
                        let _ = SetFocus(track);
                    }
                    let _ = EnableWindow(button, config.card_height.is_some());
                    let _ = InvalidateRect(button, None, false);
                }
            }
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
        let height = config.card_height.unwrap_or_default() as isize;
        let _ = PostMessageW(
            self.controller,
            CHANGED,
            WPARAM(config.encode() as usize),
            LPARAM(height << 2 | action),
        );
    }

    unsafe fn values(&self, hwnd: HWND, config: Config, previous: Option<Config>) {
        let values = |config: Config| {
            [
                config.width,
                config.duration_tenths,
                config.height(),
                config.opacity,
            ]
        };
        let old = previous.map(values);
        for (index, value) in values(config).into_iter().enumerate() {
            if old.is_some_and(|old| old[index] == value) {
                continue;
            }
            if let Ok(control) = GetDlgItem(hwnd, VALUE[index] as i32) {
                let label = wide(&match index {
                    0 | 2 => format!("{value} DIP"),
                    1 => format!("{}.{} 秒", value / 10, value % 10),
                    _ => format!("{value}%"),
                });
                let _ = SetWindowTextW(control, PCWSTR(label.as_ptr()));
            }
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            for font in self.fonts.get() {
                let _ = DeleteObject(font);
            }
            for brush in self.surface_brushes.get() {
                let _ = DeleteObject(brush);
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

fn options(id: usize) -> &'static [&'static str] {
    match id as u16 {
        THEME => THEMES,
        DENSITY => DENSITIES,
        _ => POSITIONS,
    }
}

unsafe fn surface_brushes(palette: &Palette) -> [HBRUSH; 2] {
    [palette.surface, palette.notice_surface].map(|color| CreateSolidBrush(rgb(color)))
}

unsafe fn control_colors(hwnd: HWND) -> &'static Palette {
    let Ok(parent) = GetParent(hwnd) else {
        return &design::DARK;
    };
    let pointer = GetWindowLongPtrW(parent, GWLP_USERDATA) as *const Panel;
    pointer.as_ref().map_or(&design::DARK, Panel::colors)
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
        WM_CAPTURECHANGED => {
            let result = DefSubclassProc(hwnd, msg, wparam, lparam);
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
    let palette = control_colors(slider);
    let mut bounds = RECT::default();
    let _ = GetClientRect(slider, &mut bounds);
    fill(dc, bounds, 0, palette.surface);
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
    let radius = scale(6);
    let half_track = scale(3);
    fill(
        dc,
        rect(channel.left, y - half_track, channel.right, y + half_track),
        scale(6),
        palette.control_edge,
    );
    if x > channel.left {
        fill(
            dc,
            rect(channel.left, y - half_track, x, y + half_track),
            scale(6),
            palette.text,
        );
    }
    if GetFocus() == slider {
        let halo = radius + scale(3);
        fill(
            dc,
            rect(x - halo, y - halo, x + halo, y + halo),
            halo * 2,
            palette.control_edge,
        );
    }
    fill(
        dc,
        rect(x - radius, y - radius, x + radius, y + radius),
        radius * 2,
        palette.text,
    );
}

unsafe extern "system" fn combo_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    id: usize,
) -> LRESULT {
    match msg {
        WM_PAINT | WM_PRINTCLIENT => {
            let palette = control_colors(hwnd);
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
            let selected = SendMessageW(hwnd, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as usize;
            let font = HFONT(SendMessageW(hwnd, WM_GETFONT, WPARAM(0), LPARAM(0)).0 as *mut _);
            let is_focused = GetFocus() == hwnd;
            fill(dc, bounds, 0, palette.surface);
            outline(
                dc,
                bounds,
                dpi,
                if is_focused {
                    palette.blue
                } else {
                    palette.control_edge
                },
                palette.field,
            );
            if let Some(label) = options(id).get(selected) {
                text(
                    dc,
                    font,
                    label,
                    rect(scale(11), 0, bounds.right - scale(26), bounds.bottom),
                    palette.text,
                    DT_LEFT,
                );
            }
            let cx = bounds.right - scale(16);
            let cy = bounds.bottom / 2;
            let _ = SetDCPenColor(dc, rgb(palette.muted));
            let previous = SelectObject(dc, GetStockObject(DC_PEN));
            let _ = MoveToEx(dc, cx - scale(4), cy - scale(2), None);
            let _ = LineTo(dc, cx, cy + scale(2));
            let _ = LineTo(dc, cx + scale(5), cy - scale(3));
            SelectObject(dc, previous);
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

fn tile_bounds(index: usize) -> [i32; 4] {
    if SLIDER_PAGES[index] == Page::General {
        return design::TILE_RECT;
    }
    let mut bounds = design::APPEARANCE_TILE_RECT;
    bounds[0] += [0, 0, 1, 2][index] * design::APPEARANCE_TILE_STEP;
    bounds
}

fn rgb(color: u32) -> COLORREF {
    COLORREF(((color & 0xff) << 16) | (color & 0xff00) | (color >> 16))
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

unsafe fn outline(dc: HDC, bounds: RECT, dpi: u32, edge: u32, interior: u32) {
    let inset = px(1, dpi);
    fill(dc, bounds, px(16, dpi), edge);
    fill(
        dc,
        rect(
            bounds.left + inset,
            bounds.top + inset,
            bounds.right - inset,
            bounds.bottom - inset,
        ),
        px(14, dpi),
        interior,
    );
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
