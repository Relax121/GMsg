mod dnd;
mod icon;
mod listener;
mod notification_center;
mod position_picker;
mod render;
mod rules;
mod settings;
mod startup;

use std::{
    cell::RefCell,
    collections::VecDeque,
    mem::size_of,
    path::Path,
    ptr,
    sync::{mpsc, Arc},
};
use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{
            Diagnostics::Debug::MessageBeep,
            LibraryLoader::GetModuleHandleW,
            ProcessStatus::EmptyWorkingSet,
            Registry::*,
            SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime, GetTickCount64},
            Threading::GetCurrentProcess,
            Time::{FileTimeToSystemTime, SystemTimeToFileTime, TzSpecificLocalTimeToSystemTimeEx},
            WinRT::*,
        },
        UI::{
            Accessibility::*, Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*,
            Shell::*, WindowsAndMessaging::*,
        },
    },
    UI::Shell::FocusSessionManager,
};

use crate::core::{
    self, px, Anchor, CardOptions, Config, Lifetime, Placement, Point, Rect, Theme, LIMIT,
};
use crate::design::{self, Language, Text};
use icon::{AppIcon, Icon};
use listener::{Listener, Notice, WechatWatch};

const CLASS: PCWSTR = w!("GMsg.Controller.1");
const NAME: PCWSTR = w!("GMsg");
const PORTABLE_CONTROLLER: PCWSTR = w!("GMsg.Portable");
const PACKAGED_CONTROLLER: PCWSTR = w!("GMsg.Packaged");
// Preserve preferences written by previous releases.
const REGISTRY: PCWSTR = w!("Software\\GlanceNotify");
const PREFERENCES: PCWSTR = w!("Preferences");
const LANGUAGE: PCWSTR = w!("Language");
const CUSTOM_POSITION: PCWSTR = w!("CustomPosition");
const CUSTOM_OFFSET: PCWSTR = w!("CustomPositionOffset");
const NOTIFICATION_DISPLAY: PCWSTR = w!("NotificationDisplay");
const WECHAT_ALERTS: PCWSTR = w!("WeChatAlerts");
const CARD_OPTIONS: PCWSTR = w!("CardOptions");
const TIMER: usize = 1;
const PAUSE_TIMER: usize = 2;
const TRAY: u32 = WM_APP + 1;
const NEW_NOTICE: u32 = WM_APP + 2;
const ACCESS_CHANGED: u32 = WM_APP + 3;
const CHANGED: u32 = WM_APP + 4;
const CLOSED_SETTINGS: u32 = WM_APP + 5;
const SEND_DEMO: u32 = WM_APP + 6;
const REQUEST_ACCESS: u32 = WM_APP + 7;
const CARD_EVENT: u32 = WM_APP + 8;
const OPEN_SETTINGS: u32 = WM_APP + 9;
const TOGGLE_PAUSE: u32 = WM_APP + 10;
const FOREGROUND_CHANGED: u32 = WM_APP + 11;
const ICON_READY: u32 = WM_APP + 12;
const DND_CHANGED: u32 = WM_APP + 13;
const TOGGLE_STARTUP: u32 = WM_APP + 14;
const STARTUP_READY: u32 = WM_APP + 15;
const CHECK_UPDATES: u32 = WM_APP + 16;
const OPEN_SYSTEM_NOTIFICATIONS: u32 = WM_APP + 17;
const NOTIFICATION_CENTER_OPENED: u32 = WM_APP + 18;
const POSITION_PICKED: u32 = WM_APP + 19;
const LANGUAGE_CHANGED: u32 = WM_APP + 21;
const WECHAT_ALERTS_CHANGED: u32 = WM_APP + 22;
const NEW_WECHAT_NOTICE: u32 = WM_APP + 23;
const DISPLAY_CHANGED: u32 = WM_APP + 24;
const CARD_OPTIONS_CHANGED: u32 = WM_APP + 25;
const TIMED_PAUSE: u32 = WM_APP + 26;
const RECENT_READ: u32 = WM_APP + 27;
const RECENT_OPEN: u32 = WM_APP + 28;
const RECENT_LIMIT: usize = 8;
const PRIMARY_DISPLAY: u32 = 0x7fff_fffe;
const POINTER_DISPLAY: u32 = 0x7fff_ffff;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

pub fn run() -> i32 {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let command = command
        .as_deref()
        .and_then(|arg| arg.to_str())
        .unwrap_or("");
    if command == "--design-model" {
        return match args.next() {
            Some(path) => i32::from(crate::design::export(Path::new(&path)).is_err()),
            None => 2,
        };
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if RoInitialize(RO_INIT_SINGLETHREADED).is_err() {
            return 1;
        }
        let command = if Listener::packaged() && startup::activation() {
            "--background"
        } else {
            command
        };
        let result = match command {
            "--export-media" => args
                .next()
                .map(|path| export_media(Path::new(&path)))
                .unwrap_or(2),
            "--demo" | "--background" | "--settings" | "--quit" | "--toggle" | "" => {
                desktop(command).map(|_| 0).unwrap_or(1)
            }
            _ => 2,
        };
        RoUninitialize();
        result
    }
}

unsafe fn desktop(command: &str) -> Result<()> {
    let action = match command {
        "--demo" => SEND_DEMO,
        "--quit" => WM_CLOSE,
        "--toggle" => TOGGLE_PAUSE,
        "--background" => 0,
        _ => OPEN_SETTINGS,
    };
    let name = if Listener::packaged() {
        PACKAGED_CONTROLLER
    } else {
        PORTABLE_CONTROLLER
    };
    if let Ok(existing) = FindWindowW(CLASS, name) {
        if action != 0 {
            if action == OPEN_SETTINGS {
                let mut process = 0;
                GetWindowThreadProcessId(existing, Some(&mut process));
                let _ = AllowSetForegroundWindow(process);
            }
            PostMessageW(existing, action, WPARAM(0), LPARAM(0))?;
        }
        return Ok(());
    }
    if matches!(action, WM_CLOSE | TOGGLE_PAUSE) {
        return Ok(());
    }
    register_classes();
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        CLASS,
        name,
        WS_OVERLAPPED,
        0,
        0,
        0,
        0,
        None,
        None,
        instance(),
        None,
    )?;
    APP.with_borrow_mut(|state| *state = Some(App::new(hwnd)));
    if action != 0 {
        let _ = PostMessageW(hwnd, action, WPARAM(0), LPARAM(0));
    }
    let mut message = MSG::default();
    loop {
        let status = GetMessageW(&mut message, None, 0, 0).0;
        if status <= 0 {
            break;
        }
        let panel = APP.with_borrow(|app| app.as_ref().map(|app| app.panel).unwrap_or_default());
        if !panel.is_invalid() && matches!(message.message, WM_MOUSEMOVE | WM_MOUSELEAVE) {
            settings::pointer_message(panel, &message);
        }
        if panel.is_invalid() || !IsDialogMessageW(panel, &mut message).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    APP.with_borrow_mut(|state| {
        state.take();
    });
    Ok(())
}

pub fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

unsafe fn ui_font(size: i32, dpi: u32, weight: i32, face: PCWSTR) -> HFONT {
    CreateFontW(
        -px(size, dpi),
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
        CLEARTYPE_QUALITY.0 as u32,
        0,
        face,
    )
}

pub fn instance() -> HINSTANCE {
    HINSTANCE(unsafe { GetModuleHandleW(None) }.unwrap_or_default().0)
}

unsafe fn register_classes() {
    let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
    let classes: [(PCWSTR, WNDPROC, HBRUSH); 5] = [
        (CLASS, Some(controller), HBRUSH::default()),
        (render::CLASS, Some(card), HBRUSH::default()),
        (
            position_picker::CLASS,
            Some(position_picker::procedure),
            HBRUSH::default(),
        ),
        (
            settings::CLASS,
            Some(settings::procedure),
            GetSysColorBrush(COLOR_BTNFACE),
        ),
        (
            settings::PAGE_CLASS,
            Some(settings::page_procedure),
            HBRUSH::default(),
        ),
    ];
    for (name, procedure, brush) in classes {
        let (icon, small_icon) = if name == settings::CLASS {
            let dpi = GetDpiForSystem();
            (
                app_icon(),
                load_app_icon(
                    GetSystemMetricsForDpi(SM_CXSMICON, dpi),
                    GetSystemMetricsForDpi(SM_CYSMICON, dpi),
                ),
            )
        } else {
            (HICON::default(), HICON::default())
        };
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: procedure,
            hInstance: instance(),
            hCursor: cursor,
            hIcon: icon,
            hIconSm: small_icon,
            hbrBackground: brush,
            lpszClassName: name,
            ..Default::default()
        });
    }
}

unsafe extern "system" fn controller(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    if msg == TRAY {
        match lparam.0 as u16 as u32 {
            WM_CONTEXTMENU | WM_RBUTTONUP => tray_popup(hwnd, false),
            NIN_SELECT | NIN_KEYSELECT => tray_popup(hwnd, true),
            _ => {}
        }
        return LRESULT(0);
    }
    let handled = APP.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        state
            .as_mut()
            .is_some_and(|app| app.message(msg, wparam, lparam))
    });
    if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn card(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
    }
    let controller = HWND(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut _);
    let notify = |event| {
        let _ = PostMessageW(
            controller,
            CARD_EVENT,
            WPARAM(hwnd.0 as usize),
            LPARAM(event),
        );
    };
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if track_hover(hwnd) {
                notify(1);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let _ = RemovePropW(hwnd, w!("GMsg.Hover"));
            notify(2);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            notify(5);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let mut bounds = RECT::default();
            let dpi = GetDpiForWindow(hwnd).max(96);
            let inset = px(render::CLOSE_INSET, dpi);
            let size = px(render::CLOSE_SIZE, dpi);
            let x = i32::from(lparam.0 as i16);
            let y = i32::from((lparam.0 >> 16) as i16);
            let close = GetClientRect(hwnd, &mut bounds).is_ok()
                && (bounds.right - inset - size..bounds.right - inset).contains(&x)
                && (inset..inset + size).contains(&y);
            notify(if close { 6 } else { 3 });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            notify(4);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let _ = RemovePropW(hwnd, w!("GMsg.Hover"));
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn track_hover(hwnd: HWND) -> bool {
    if !GetPropW(hwnd, w!("GMsg.Hover")).is_invalid() {
        return false;
    }
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    if TrackMouseEvent(&mut track).is_err() {
        return false;
    }
    SetPropW(hwnd, w!("GMsg.Hover"), HANDLE(1usize as *mut _)).is_ok()
}

struct Card {
    hwnd: HWND,
    notice: Notice,
    life: Lifetime,
    surface: Option<(i32, i32, u32, render::CardStyle, render::Bitmap)>,
    presented: Option<(i32, i32, u8)>,
    left_down: bool,
    slot: usize,
    slide: f32,
    arrivals: u16,
    latest_arrival: u64,
    merged_events: [u64; LIMIT],
}

impl Card {
    fn new(owner: HWND, config: Config, notice: Notice, now: u64, preview: bool) -> Result<Self> {
        let mut extended = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        if preview {
            extended |= WS_EX_TRANSPARENT;
        }
        let hwnd = unsafe {
            CreateWindowExW(
                extended,
                render::CLASS,
                NAME,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                instance(),
                Some(owner.0.cast_const()),
            )?
        };
        Ok(Self {
            hwnd,
            notice,
            life: Lifetime::new(now, config.duration_ms()),
            surface: None,
            presented: None,
            left_down: false,
            slot: 0,
            slide: 0.0,
            arrivals: 1,
            latest_arrival: now,
            merged_events: [0; LIMIT],
        })
    }

    fn present(
        &mut self,
        canvas: &render::Canvas,
        place: Placement,
        dpi: u32,
        config: Config,
        style: render::CardStyle,
        (alpha, slide): (u8, f32),
    ) -> Result<()> {
        let key = (place.width, place.height, dpi, style);
        let repaint = self
            .surface
            .as_ref()
            .is_none_or(|(w, h, d, old, _)| (*w, *h, *d, *old) != key);
        if repaint {
            match self.surface.as_mut() {
                Some((w, h, old_dpi, old, bitmap))
                    if (*w, *h, *old_dpi) == (key.0, key.1, key.2) =>
                {
                    canvas.paint_into(bitmap, place, dpi, style, &self.notice)?;
                    *old = style;
                }
                _ => {
                    self.surface = Some((
                        key.0,
                        key.1,
                        key.2,
                        key.3,
                        canvas.paint(place, dpi, style, &self.notice)?,
                    ));
                }
            }
        }
        let shift = (slide * px(10, dpi) as f32).round() as i32
            * if config.anchor.bottom() { 1 } else { -1 };
        let frame = (place.x, place.y + shift, alpha);
        if repaint || self.presented != Some(frame) {
            if let Some((_, _, _, _, surface)) = self.surface.as_ref() {
                surface.present(self.hwnd, frame.0, frame.1, frame.2)?;
            }
            if self.presented.is_none() {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                self.life = Lifetime::new(tick(), config.duration_ms());
            }
            self.presented = Some(frame);
        }
        self.slide = slide;
        Ok(())
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct IconJob {
    card: HWND,
    app_id: String,
    reply: mpsc::Receiver<Option<Arc<AppIcon>>>,
}

struct Recent {
    id: u32,
    app: String,
    body: String,
    sender: String,
    local_wechat: bool,
}

impl Recent {
    fn from_notice(id: u32, notice: &Notice, hide_body: bool) -> Self {
        Self {
            id,
            app: notice.app.clone(),
            sender: notice.rule_sender().into(),
            body: if hide_body {
                String::new()
            } else {
                notice.body.clone()
            },
            local_wechat: notice.id.is_none(),
        }
    }
}

struct App {
    hwnd: HWND,
    panel: HWND,
    config: Config,
    card_options: CardOptions,
    persisted_card_options: CardOptions,
    display: u32,
    persisted_display: u32,
    light: bool,
    language: Language,
    persisted_language: Language,
    wechat_alerts: bool,
    persisted_wechat_alerts: bool,
    persisted: Config,
    custom_offset: Option<Point>,
    persisted_offset: Option<Point>,
    listener: Option<Listener>,
    wechat_watch: Option<WechatWatch>,
    dnd_watch: Option<dnd::Watch>,
    startup: startup::State,
    access_state: settings::Access,
    paused: bool,
    pause_until: Option<u64>,
    canvas: Option<render::Canvas>,
    animated: bool,
    cards: [Option<Card>; LIMIT],
    recent: VecDeque<Recent>,
    recent_sequence: u32,
    rules: Vec<rules::Rule>,
    last_sender: String,
    icon_job: Option<IconJob>,
    navigation: Option<std::thread::JoinHandle<()>>,
    pending: Option<Notice>,
    preview: Option<Card>,
    preview_end: Option<u64>,
    area: Option<(Rect, u32)>,
    motion: bool,
    hooked: HWINEVENTHOOK,
    tray: NOTIFYICONDATAW,
    taskbar_created: u32,
    sample: usize,
}

impl App {
    fn new(hwnd: HWND) -> Self {
        let mut config = read_config();
        let display = read_dword(REGISTRY, NOTIFICATION_DISPLAY)
            .filter(|&number| number != 0)
            .unwrap_or(design::DEFAULT_DISPLAY as u32);
        let card_options = read_dword(REGISTRY, CARD_OPTIONS)
            .and_then(CardOptions::decode)
            .unwrap_or_default();
        let persisted_offset = read_point(CUSTOM_OFFSET);
        let custom_offset = persisted_offset.or_else(|| {
            let point = read_point(CUSTOM_POSITION)?;
            let monitor = unsafe {
                MonitorFromPoint(
                    POINT {
                        x: point.x,
                        y: point.y,
                    },
                    MONITOR_DEFAULTTONEAREST,
                )
            };
            let (work, _) = monitor_area(monitor)?;
            Some(Point {
                x: point.x.saturating_sub(work.left),
                y: point.y.saturating_sub(work.top),
            })
        });
        let language =
            Language::from_setting(read_dword(REGISTRY, LANGUAGE).unwrap_or_default() as usize);
        let wechat_alerts = read_dword(REGISTRY, WECHAT_ALERTS) == Some(1);
        if config.anchor == Anchor::Custom && custom_offset.is_none() {
            config.anchor = Anchor::BottomRight;
        }
        let mut app = Self {
            hwnd,
            panel: HWND::default(),
            config,
            card_options,
            persisted_card_options: card_options,
            display,
            persisted_display: display,
            light: light_theme(config.theme),
            language,
            persisted_language: language,
            wechat_alerts,
            persisted_wechat_alerts: wechat_alerts,
            persisted: config,
            custom_offset,
            persisted_offset,
            listener: None,
            wechat_watch: None,
            dnd_watch: dnd::Watch::new(hwnd),
            startup: startup::State::Unavailable,
            access_state: settings::Access::Preview,
            paused: false,
            pause_until: None,
            canvas: None,
            animated: false,
            cards: [const { None }; LIMIT],
            recent: VecDeque::new(),
            recent_sequence: 0,
            rules: rules::read(),
            last_sender: String::new(),
            icon_job: None,
            navigation: None,
            pending: None,
            preview: None,
            preview_end: None,
            area: None,
            motion: animations_enabled(),
            hooked: HWINEVENTHOOK::default(),
            tray: NOTIFYICONDATAW::default(),
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            sample: 0,
        };
        app.add_tray();
        app.refresh_access();
        app.update_wechat_watch();
        trim();
        app
    }

    fn message(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        if self.pause_until.is_some_and(|deadline| tick() >= deadline) {
            self.set_pause(false, None);
        }
        match msg {
            WM_CLOSE => unsafe {
                self.wechat_watch.take();
                self.dnd_watch.take();
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.tray);
                let _ = DestroyWindow(self.hwnd);
            },
            WM_TIMER if wparam.0 == TIMER => self.refresh(),
            WM_TIMER if wparam.0 == PAUSE_TIMER => {
                if let Some(deadline) = self.pause_until {
                    self.arm_pause(deadline);
                }
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DISPLAYCHANGE => {
                if msg != WM_DISPLAYCHANGE {
                    self.update_appearance();
                }
                self.motion = animations_enabled();
                self.area = None;
                self.suppress_existing();
            }
            OPEN_SETTINGS => self.show_settings(),
            SEND_DEMO => {
                if !self.paused && !dnd::active() {
                    let notice = Notice::sample(self.sample, self.language);
                    self.sample = self.sample.wrapping_add(1);
                    self.push(notice);
                }
            }
            TOGGLE_PAUSE => self.set_pause(!self.paused, None),
            TIMED_PAUSE => {
                let duration = if wparam.0 == 1 {
                    Some(3_600_000)
                } else {
                    until_midnight_ms()
                };
                if let Some(duration) = duration {
                    self.set_pause(true, Some(tick() + duration));
                }
            }
            RECENT_OPEN | RECENT_READ => {
                if msg == RECENT_OPEN {
                    if let Some(index) = self
                        .recent
                        .iter()
                        .position(|item| item.id == wparam.0 as u32)
                    {
                        self.recent.remove(index);
                        notification_center::open(
                            None,
                            self.hwnd,
                            HWND::default(),
                            &mut self.navigation,
                        );
                    }
                } else {
                    self.recent.clear();
                }
                if self.recent.is_empty() {
                    self.recent = VecDeque::new();
                }
                self.update_tray_tip();
            }
            TOGGLE_STARTUP => {
                if self.startup == startup::State::Managed {
                    self.open_settings_link(w!("ms-settings:startupapps"));
                } else if matches!(self.startup, startup::State::Off | startup::State::On) {
                    self.request_startup(true);
                }
            }
            STARTUP_READY => self.set_startup(startup::State::from_message(wparam.0)),
            CHECK_UPDATES => {
                self.open_settings_link(w!("https://github.com/Relax121/GMsg/releases/latest"))
            }
            OPEN_SYSTEM_NOTIFICATIONS => self.open_settings_link(w!("ms-settings:notifications")),
            REQUEST_ACCESS => self.request_access(),
            ACCESS_CHANGED => {
                if let Some(listener) = self.listener.as_mut() {
                    listener.permission_result();
                }
                self.refresh_access();
            }
            NEW_NOTICE | NEW_WECHAT_NOTICE => self.notifications(),
            ICON_READY => self.icon_ready(),
            DND_CHANGED => {
                self.sync_status();
                if dnd::active() {
                    if let Some(listener) = self.listener.as_ref() {
                        listener.take_new();
                    }
                    self.refresh();
                }
            }
            LANGUAGE_CHANGED => self.change_language(Language::from_setting(wparam.0)),
            WECHAT_ALERTS_CHANGED => self.set_wechat_alerts(wparam.0 != 0),
            DISPLAY_CHANGED if wparam.0 as u32 != 0 => {
                self.display = wparam.0 as u32;
                self.area = None;
                self.persist();
                self.live_preview(false);
            }
            CARD_OPTIONS_CHANGED => {
                if let Some(options) = CardOptions::decode(wparam.0 as u32) {
                    let preview = options.hide_body != self.card_options.hide_body;
                    self.card_options = options;
                    if options.hide_body {
                        for item in &mut self.recent {
                            item.body = String::new();
                        }
                    }
                    self.persist();
                    self.refresh();
                    if preview {
                        self.live_preview(false);
                    }
                }
            }
            CHANGED => {
                if let Some(config) = Config::decode(wparam.0 as u32) {
                    let theme_changed = self.config.theme != config.theme;
                    self.config = config;
                    if theme_changed {
                        self.update_appearance();
                    }
                    if lparam.0 != 1 {
                        self.persist();
                    }
                    if lparam.0 != 0 {
                        self.live_preview(lparam.0 == 1);
                    }
                }
            }
            POSITION_PICKED => {
                self.custom_offset = Some(Point {
                    x: wparam.0 as i32,
                    y: lparam.0 as i32,
                });
                self.config.anchor = Anchor::Custom;
                self.persist();
                self.live_preview(false);
            }
            CLOSED_SETTINGS if wparam.0 == self.panel.0 as usize => {
                self.settings_closed();
            }
            CARD_EVENT => self.card_input(HWND(wparam.0 as *mut _), lparam.0),
            NOTIFICATION_CENTER_OPENED => {
                let hwnd = HWND(wparam.0 as *mut _);
                if let Some(slot) = self
                    .cards
                    .iter_mut()
                    .find(|slot| slot.as_ref().is_some_and(|card| card.hwnd == hwnd))
                {
                    *slot = None;
                    self.refresh();
                }
            }
            FOREGROUND_CHANGED => self.suppress_existing(),
            _ if msg == self.taskbar_created && msg != 0 => self.add_tray(),
            _ => return false,
        }
        true
    }

    fn show_settings(&mut self) {
        if !self.panel.is_invalid() && !unsafe { IsWindow(self.panel).as_bool() } {
            self.settings_closed();
        }
        if self.access_state != settings::Access::Waiting {
            self.refresh_access();
        }
        if self.panel.is_invalid() {
            self.update_appearance();
            self.panel = settings::show(settings::Initial {
                controller: self.hwnd,
                config: self.config,
                card_options: self.card_options,
                display: self.display,
                custom_offset: self.custom_offset,
                light: self.light,
                language: self.language,
                status: self.visible_status(),
                access: self.access_state,
                startup: self.startup,
                wechat_alerts: self.wechat_alerts,
                wechat_preview_ready: self.wechat_preview_ready(),
            })
            .unwrap_or_default();
        }
        if !self.panel.is_invalid() {
            unsafe {
                let _ = ShowWindow(self.panel, SW_RESTORE);
                let _ = SetForegroundWindow(self.panel);
            }
            if Listener::packaged() {
                self.request_startup(false);
            }
        }
    }

    fn update_appearance(&mut self) {
        let light = light_theme(self.config.theme);
        if self.light != light {
            self.light = light;
            settings::set_appearance(self.panel, light);
        }
    }

    fn change_language(&mut self, language: Language) {
        if self.language == language {
            return;
        }
        self.language = language;
        for card in self.cards.iter_mut().flatten().chain(self.preview.as_mut()) {
            if card.notice.localize_sample(language) {
                card.surface = None;
            }
        }
        if let Some(notice) = self.pending.as_mut() {
            notice.localize_sample(language);
        }
        self.persist();
        self.refresh();
    }

    fn settings_closed(&mut self) {
        self.panel = HWND::default();
        self.preview = None;
        self.preview_end = None;
        self.persist();
        self.refresh();
        if self.canvas.is_none() {
            trim();
        }
    }

    fn set_wechat_alerts(&mut self, enabled: bool) {
        if self.wechat_alerts == enabled {
            return;
        }
        self.wechat_alerts = enabled;
        self.update_wechat_watch();
        if let Some(listener) = self.listener.as_ref() {
            listener.set_wechat_alerts(enabled);
        }
        if !enabled {
            self.recent.retain(|entry| !entry.local_wechat);
            if self.recent.is_empty() {
                self.recent = VecDeque::new();
            }
            self.update_tray_tip();
            if self.pending.as_ref().is_some_and(Notice::is_wechat) {
                self.pending = None;
            }
            for card in &mut self.cards {
                if card.as_ref().is_some_and(|card| card.notice.is_wechat()) {
                    *card = None;
                }
            }
            self.refresh();
        }
        self.persist();
    }

    fn update_wechat_watch(&mut self) {
        if self.wechat_alerts && !self.paused {
            if self.wechat_watch.is_none() {
                self.wechat_watch = WechatWatch::start(self.hwnd);
            }
        } else {
            self.wechat_watch.take();
        }
        settings::set_wechat_preview_ready(self.panel, self.wechat_preview_ready());
    }

    fn wechat_preview_ready(&self) -> bool {
        self.wechat_watch
            .as_ref()
            .is_some_and(WechatWatch::preview_ready)
    }

    fn request_startup(&mut self, toggle: bool) {
        if self.startup != startup::State::Checking && startup::request(self.hwnd, toggle) {
            self.set_startup(startup::State::Checking);
        }
    }

    fn set_startup(&mut self, state: startup::State) {
        self.startup = state;
        if !self.panel.is_invalid() {
            settings::set_startup(self.panel, state);
        }
    }

    fn open_settings_link(&self, target: PCWSTR) {
        let result =
            unsafe { ShellExecuteW(self.panel, w!("open"), target, None, None, SW_SHOWNORMAL) };
        if result.0 as isize <= 32 {
            let message = wide(design::LINK_ERROR.get(self.language));
            unsafe {
                MessageBoxW(
                    self.panel,
                    PCWSTR(message.as_ptr()),
                    NAME,
                    MB_OK | MB_ICONWARNING,
                )
            };
        }
    }

    fn refresh_access(&mut self) {
        use settings::Access;
        let packaged = Listener::packaged();
        if self.listener.is_none() && packaged {
            self.listener = Listener::new(self.wechat_alerts).ok();
            if let Some(listener) = self.listener.as_ref() {
                listener.set_paused(self.paused);
            }
        }
        self.access_state = match self
            .listener
            .as_mut()
            .map(|listener| listener.attach(self.hwnd))
        {
            Some(Ok(listener::Access::Connected)) => Access::Connected,
            Some(Ok(listener::Access::NeedsConsent)) => Access::NeedsConsent,
            Some(Ok(listener::Access::Denied)) => Access::Denied,
            None if !packaged => Access::Preview,
            _ => Access::Retry,
        };
        if !matches!(self.access_state, Access::Connected) {
            self.recent.retain(|entry| entry.local_wechat);
            if self.recent.is_empty() {
                self.recent = VecDeque::new();
            }
            self.update_tray_tip();
        }
        self.sync_status();
    }

    fn visible_status(&self) -> Text {
        if dnd::active() {
            design::DND_STATUS
        } else if self.paused {
            design::PAUSED_STATUS
        } else {
            self.access_state.status()
        }
    }

    fn sync_status(&self) {
        if !self.panel.is_invalid() {
            settings::set_status(self.panel, self.visible_status(), self.access_state);
        }
    }

    fn request_access(&mut self) {
        use settings::Access;
        match self.access_state {
            Access::NeedsConsent => {
                self.access_state = if self
                    .listener
                    .as_mut()
                    .is_some_and(|listener| listener.request(self.hwnd).is_ok())
                {
                    Access::Waiting
                } else {
                    Access::Retry
                };
                self.sync_status();
            }
            Access::Denied => self.open_settings_link(w!("ms-settings:privacy-notifications")),
            Access::Retry => self.refresh_access(),
            _ => {}
        }
    }

    fn notifications(&mut self) {
        settings::set_wechat_preview_ready(self.panel, self.wechat_preview_ready());
        let system = self.listener.as_ref().map(Listener::take_new);
        let wechat = self
            .wechat_watch
            .as_ref()
            .map(|watch| watch.take(self.language))
            .unwrap_or_default();
        if (system.as_ref().is_none_or(|notices| notices[0].is_none()) && wechat.is_empty())
            || self.paused
            || quiet()
        {
            return;
        }

        for notice in system.into_iter().flatten().flatten().chain(wechat) {
            if !notice.rule_sender().is_empty() && self.last_sender != notice.rule_sender() {
                self.last_sender.clear();
                self.last_sender.push_str(notice.rule_sender());
            }
            if rules::find(&self.rules, notice.rule_sender())
                .is_some_and(|rule| rule.blocked || rule.muted(tick()))
            {
                continue;
            }
            let matches = |other| {
                notice.is_duplicate_of(other) || notice.matches_wechat_from_other_source(other)
            };
            let duplicate = self.cards.iter().flatten().any(|card| {
                matches(&card.notice)
                    || card.arrivals > 1
                        && notice
                            .event_fingerprint()
                            .is_some_and(|id| card.merged_events.contains(&id))
            }) || self.pending.as_ref().is_some_and(matches);
            if !duplicate {
                self.push_received(notice);
            }
        }
    }

    fn push_received(&mut self, mut notice: Notice) {
        let now = tick();
        self.sync_hover(now);
        let candidate = self.cards.iter_mut().flatten().find(|card| {
            now.saturating_sub(card.latest_arrival) <= 1_000
                && !card.life.is_hovered()
                && !card.life.is_exiting()
                && card.notice.can_group_with(&notice)
        });
        if let Some(card) = candidate {
            if let Some(id) = card.notice.event_fingerprint() {
                card.merged_events.rotate_right(1);
                card.merged_events[0] = id;
            }
            // The icon belongs to the same source, and may have an in-flight lookup.
            std::mem::swap(&mut notice.icon, &mut card.notice.icon);
            card.notice = notice;
            card.arrivals = card.arrivals.saturating_add(1);
            card.latest_arrival = now;
            card.life = Lifetime::new(now, self.config.duration_ms());
            card.left_down = false;
            self.refresh();
        } else {
            self.push(notice);
        }
    }

    fn change_rules(
        &mut self,
        update: impl FnOnce(&mut Vec<rules::Rule>) -> bool,
        save: bool,
    ) -> bool {
        let mut next = self.rules.clone();
        if !update(&mut next) || save && !rules::write(&next) {
            return false;
        }
        self.rules = next;
        let now = tick();
        let hidden =
            |sender: &str| rules::find(&self.rules, sender).is_some_and(|rule| rule.hide_body);
        let blocked = |sender: &str| {
            rules::find(&self.rules, sender).is_some_and(|rule| rule.blocked || rule.muted(now))
        };
        for card in &mut self.cards {
            if card
                .as_ref()
                .is_some_and(|card| blocked(card.notice.rule_sender()))
            {
                *card = None;
            }
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|notice| blocked(notice.rule_sender()))
        {
            self.pending = None;
        }
        for item in &mut self.recent {
            if hidden(item.sender.as_str()) {
                item.body = String::new();
            }
        }
        self.refresh();
        true
    }

    fn push(&mut self, notice: Notice) {
        self.sync_hover(tick());
        self.preview = None;
        self.preview_end = None;
        self.pending = Some(notice);
        self.refresh();
    }

    fn insert(&mut self, mut notice: Notice, now: u64) {
        let play_sound = notice.is_live() && notice.id.is_none() && !self.card_options.sound_off;
        if !notice.app_id.is_empty() {
            for card in self
                .cards
                .iter()
                .flatten()
                .filter(|card| card.notice.app_id == notice.app_id)
            {
                if let Icon::Ready(icon) = &card.notice.icon {
                    notice.icon = Icon::Ready(icon.clone());
                    break;
                }
            }
        }
        if let Ok(card) = Card::new(self.hwnd, self.config, notice, now, false) {
            self.cards.rotate_right(1);
            self.cards[0] = Some(card);
            if play_sound {
                // WinRT Toasters and Phone Link already use their own Windows sounds.
                unsafe {
                    let _ = MessageBeep(MB_OK);
                }
            }
        }
    }

    fn start_icon_lookup(&mut self) {
        if self.icon_job.is_some() {
            return;
        }
        let Some(card) = self
            .cards
            .iter_mut()
            .flatten()
            .find(|card| matches!(card.notice.icon, Icon::Pending(_)))
        else {
            return;
        };
        let Icon::Pending(display) = std::mem::replace(&mut card.notice.icon, Icon::Loading) else {
            return;
        };
        let window = self.hwnd.0 as usize;
        let app_id = card.notice.app_id.clone();
        let (send, reply) = mpsc::sync_channel(1);
        let started = std::thread::Builder::new()
            .name("GMsg icon".into())
            .spawn(move || {
                let pixels = icon::load(&app_id, display).map(Arc::new);
                if send.send(pixels).is_ok() {
                    unsafe {
                        let _ =
                            PostMessageW(HWND(window as *mut _), ICON_READY, WPARAM(0), LPARAM(0));
                    }
                }
            });
        if started.is_ok() {
            self.icon_job = Some(IconJob {
                card: card.hwnd,
                app_id: card.notice.app_id.clone(),
                reply,
            });
        } else {
            card.notice.icon = Icon::Ready(None);
        }
    }

    fn icon_ready(&mut self) {
        let Some(icon) = self
            .icon_job
            .as_ref()
            .and_then(|job| job.reply.try_recv().ok())
        else {
            return;
        };
        let Some(job) = self.icon_job.take() else {
            return;
        };
        for card in self.cards.iter_mut().flatten() {
            let belongs = if job.app_id.is_empty() {
                card.hwnd == job.card && matches!(card.notice.icon, Icon::Loading)
            } else {
                card.notice.app_id == job.app_id
            };
            if belongs {
                card.notice.icon = Icon::Ready(icon.clone());
                card.surface = None;
            }
        }
        self.refresh();
        if self.canvas.is_none() && self.panel.is_invalid() {
            trim();
        }
    }

    fn live_preview(&mut self, dragging: bool) {
        if self.paused || dnd::active() {
            return;
        }
        if self.cards[0].is_some() {
            self.refresh();
            if self.cards[0].is_some() {
                return;
            }
        }
        let now = tick();
        if self.preview.is_none() {
            self.preview = Card::new(
                self.hwnd,
                self.config,
                Notice::sample(0, self.language),
                now,
                true,
            )
            .ok();
        }
        self.preview_end = if dragging {
            None
        } else {
            Some(now + self.config.duration_ms() + core::FADE_MS)
        };
        self.refresh();
    }

    fn card_input(&mut self, hwnd: HWND, event: isize) {
        let now = tick();
        if matches!(event, 1 | 2) {
            self.sync_hover(now);
            self.refresh();
            return;
        }
        for slot in &mut self.cards {
            let Some(card) = slot.as_mut().filter(|card| card.hwnd == hwnd) else {
                continue;
            };
            match event {
                3 | 6 => {
                    if std::mem::take(&mut card.left_down) && card.life.can_click(now) {
                        if event == 6 && card.life.is_hovered() {
                            *slot = None;
                        } else if card.notice.id.is_some() {
                            notification_center::open(
                                (card.arrivals == 1).then_some(&card.notice),
                                self.hwnd,
                                hwnd,
                                &mut self.navigation,
                            );
                        }
                    }
                }
                5 => card.left_down = card.life.can_click(now),
                4 => *slot = None,
                _ => {}
            }
            break;
        }
        self.refresh();
    }

    fn sync_hover(&mut self, now: u64) {
        let mut point = POINT::default();
        let Ok(()) = (unsafe { GetCursorPos(&mut point) }) else {
            return;
        };
        let hovered = unsafe { WindowFromPoint(point) };
        for card in self.cards.iter_mut().flatten() {
            let inside = card.hwnd == hovered
                && unsafe {
                    !GetPropW(hovered, w!("GMsg.Hover")).is_invalid() || track_hover(hovered)
                };
            card.life.hover(now, inside);
            if !inside {
                card.left_down = false;
            }
        }
    }

    fn suppress_existing(&mut self) {
        if self
            .cards
            .iter()
            .flatten()
            .any(|card| card.notice.is_live())
            && quiet()
        {
            for card in &mut self.cards {
                if card.as_ref().is_some_and(|card| card.notice.is_live()) {
                    *card = None;
                }
            }
            if self.pending.as_ref().is_some_and(Notice::is_live) {
                self.pending = None;
            }
        }
        self.refresh();
    }

    fn refresh(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER);
        }
        if (self.preview.is_some()
            || self.pending.is_some()
            || self.cards.iter().any(Option::is_some))
            && dnd::active()
        {
            self.clear();
            return;
        }
        let now = tick();
        if self.preview_end.is_some_and(|end| now >= end) {
            self.preview = None;
            self.preview_end = None;
        }
        let mut next = self.preview_end;
        let mut new_recent = false;
        for card in &mut self.cards {
            if card
                .as_mut()
                .is_some_and(|card| card.life.frame(now, self.motion).done)
            {
                if let Some(expired) = card.take().filter(|card| card.notice.is_live()) {
                    if self.recent.len() == RECENT_LIMIT {
                        self.recent.pop_back();
                    }
                    self.recent_sequence = self.recent_sequence.wrapping_add(1);
                    let hide = self.card_options.hide_body
                        || rules::find(&self.rules, expired.notice.rule_sender())
                            .is_some_and(|rule| rule.hide_body);
                    let mut recent =
                        Recent::from_notice(self.recent_sequence, &expired.notice, hide);
                    if !hide && expired.arrivals > 1 {
                        recent.body = design::group_summary(expired.arrivals, self.language);
                    }
                    self.recent.push_front(recent);
                    new_recent = true;
                }
            }
        }
        if new_recent {
            self.update_tray_tip();
        }
        self.compact();
        let count = self.cards.iter().position(Option::is_none).unwrap_or(LIMIT);
        let limit = self.card_options.limit;
        if count < limit {
            if let Some(notice) = self.pending.take() {
                self.insert(notice, now);
            }
        } else if (count > limit || self.pending.is_some())
            && !self
                .cards
                .iter()
                .flatten()
                .any(|card| card.life.is_exiting())
        {
            if let Some(card) = self
                .cards
                .iter_mut()
                .rev()
                .flatten()
                .find(|card| !card.life.is_hovered())
            {
                card.life.evict(now);
            }
        }
        if self.cards[0].is_none() && self.preview.is_none() {
            self.release();
            return;
        }
        if self.area.is_none() {
            self.area = monitor_area(notification_monitor(self.display));
        }
        if self.canvas.is_none() {
            self.canvas = render::Canvas::new().ok();
        }
        let (Some((work, dpi)), Some(canvas)) = (self.area, self.canvas.as_ref()) else {
            self.clear();
            return;
        };
        let hovered = self.cards.iter().enumerate().find_map(|(index, card)| {
            let card = card.as_ref()?;
            card.life
                .is_hovered()
                .then_some((index, card.slot, card.slide))
        });
        let slots = core::stack_slots(hovered.map(|(index, slot, _)| (index, slot)));
        let config = self.config;
        let custom = self
            .custom_offset
            .filter(|_| config.anchor == Anchor::Custom)
            .map(|offset| point_with_offset(work, offset));
        let style = render::CardStyle::new(config, self.light);
        let hidden_body = self
            .card_options
            .hide_body
            .then(|| design::HIDDEN_BODY.get(self.language));
        let hidden_text = design::HIDDEN_BODY.get(self.language);
        let placement = |slot| match custom {
            Some(point) => core::custom_placement(config, work, dpi, slot, point),
            None => core::placement(config, work, dpi, slot),
        };
        let mut animating = false;
        for (card, slot) in self.cards.iter_mut().zip(slots) {
            let Some(value) = card.as_mut() else {
                break;
            };
            let frame = value.life.frame(now, self.motion);
            let place = placement(slot);
            let slide = if custom.is_some() {
                0.0
            } else {
                hovered.map_or(frame.slide, |(_, _, slide)| slide)
            };
            let hidden_body = hidden_body.or_else(|| {
                rules::find(&self.rules, value.notice.rule_sender())
                    .is_some_and(|rule| rule.hide_body)
                    .then_some(hidden_text)
            });
            let style = style
                .with_state(hidden_body, value.life.is_hovered())
                .with_group(value.arrivals, self.language);
            if value
                .present(canvas, place, dpi, config, style, (frame.alpha, slide))
                .is_err()
            {
                *card = None;
                continue;
            }
            value.slot = slot;
            earlier(&mut next, frame.next);
            animating |= frame.next.is_some_and(|deadline| deadline <= now + 16);
        }
        if let Some(card) = self.preview.as_mut() {
            let life = self.preview_end.map_or(255, |end| {
                (end.saturating_sub(now).min(core::FADE_MS) * 255 / core::FADE_MS) as u8
            });
            let place = placement(0);
            if card
                .present(
                    canvas,
                    place,
                    dpi,
                    config,
                    style.with_state(hidden_body, false),
                    (life, 0.0),
                )
                .is_err()
            {
                self.preview = None;
                self.preview_end = None;
            } else if life < 255 {
                earlier(&mut next, Some(now + 16));
            } else if let Some(end) = self.preview_end {
                earlier(&mut next, Some(end - core::FADE_MS));
            }
        }
        self.compact();
        if self.cards[0].is_none() && self.preview.is_none() {
            self.clear();
            return;
        }
        let has_real = self
            .cards
            .iter()
            .flatten()
            .any(|card| card.notice.is_live());
        self.watch_foreground(has_real);
        self.start_icon_lookup();
        if self.animated && !animating && self.panel.is_invalid() && self.preview.is_none() {
            trim();
        }
        self.animated = animating;
        if let Some(next) = next {
            let delay = next.saturating_sub(tick()).clamp(10, u32::MAX as u64) as u32;
            unsafe {
                SetTimer(self.hwnd, TIMER, delay, None);
            }
        }
    }

    fn compact(&mut self) {
        let mut write = 0;
        for index in 0..LIMIT {
            if self.cards[index].is_some() {
                self.cards.swap(write, index);
                write += 1;
            }
        }
    }

    fn clear(&mut self) {
        self.cards = [const { None }; LIMIT];
        self.preview = None;
        self.pending = None;
        self.preview_end = None;
        self.release();
    }

    fn release(&mut self) {
        self.watch_foreground(false);
        self.area = None;
        self.animated = false;
        if self.canvas.take().is_some() && self.panel.is_invalid() {
            trim();
        }
    }

    fn watch_foreground(&mut self, enabled: bool) {
        unsafe {
            if enabled && self.hooked.is_invalid() {
                self.hooked = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(foreground_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
            } else if !enabled && !self.hooked.is_invalid() {
                let _ = UnhookWinEvent(self.hooked);
                self.hooked = HWINEVENTHOOK::default();
            }
        }
    }

    fn persist(&mut self) {
        if self.card_options != self.persisted_card_options
            && write_preference(CARD_OPTIONS, self.card_options.encode())
        {
            self.persisted_card_options = self.card_options;
        }
        if self.language != self.persisted_language
            && write_preference(LANGUAGE, self.language as u32)
        {
            self.persisted_language = self.language;
        }
        if self.wechat_alerts != self.persisted_wechat_alerts
            && write_preference(WECHAT_ALERTS, u32::from(self.wechat_alerts))
        {
            self.persisted_wechat_alerts = self.wechat_alerts;
        }
        if self.display != self.persisted_display
            && write_preference(NOTIFICATION_DISPLAY, self.display)
        {
            self.persisted_display = self.display;
        }
        if let Some(point) = self
            .custom_offset
            .filter(|_| self.custom_offset != self.persisted_offset)
        {
            let value = u64::from(point.x as u32) | (u64::from(point.y as u32) << 32);
            let status = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    REGISTRY,
                    CUSTOM_OFFSET,
                    REG_QWORD.0,
                    Some(ptr::from_ref(&value).cast()),
                    size_of::<u64>() as u32,
                )
            };
            if status != ERROR_SUCCESS {
                return;
            }
            // Save the point before the mode so a first-time write never points to missing data.
            self.persisted_offset = Some(point);
        }
        if self.config != self.persisted && write_preference(PREFERENCES, self.config.encode()) {
            self.persisted = self.config;
        }
    }

    fn add_tray(&mut self) {
        unsafe {
            let mut data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                uCallbackMessage: TRAY,
                hIcon: app_icon(),
                ..Default::default()
            };
            let name = NAME.as_wide();
            data.szTip[..name.len()].copy_from_slice(name);
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            self.tray = data;
        }
        self.update_tray_tip();
    }

    fn update_tray_tip(&mut self) {
        if self.tray.cbSize == 0 {
            return;
        }
        let caption = if self.paused {
            format!("GMsg · {}", design::RESUME_LABEL.get(self.language))
        } else if self.recent.is_empty() {
            "GMsg".to_owned()
        } else {
            format!(
                "GMsg · {} ({})",
                design::RECENT_LABEL.get(self.language),
                self.recent.len()
            )
        };
        self.tray.szTip.fill(0);
        for (cell, value) in self
            .tray
            .szTip
            .iter_mut()
            .take(127)
            .zip(caption.encode_utf16())
        {
            *cell = value;
        }
        let mut data = self.tray;
        let badge = (self.paused || !self.recent.is_empty())
            .then(|| {
                let color = if self.paused { 0xb06008 } else { 0xac222e };
                render::tray_badge(self.tray.hIcon, self.recent.len(), color).ok()
            })
            .flatten();
        if let Some(icon) = badge {
            data.hIcon = icon;
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
            if let Some(icon) = badge {
                let _ = DestroyIcon(icon);
            }
        }
    }

    fn set_pause(&mut self, paused: bool, deadline: Option<u64>) {
        self.paused = paused;
        self.pause_until = deadline;
        unsafe {
            let _ = KillTimer(self.hwnd, PAUSE_TIMER);
        }
        if let Some(deadline) = deadline {
            self.arm_pause(deadline);
        }
        self.update_wechat_watch();
        if let Some(listener) = self.listener.as_ref() {
            listener.set_paused(self.paused);
        }
        if self.paused {
            self.clear();
        }
        self.sync_status();
        self.update_tray_tip();
        self.refresh();
    }

    fn arm_pause(&self, deadline: u64) {
        let delay = deadline
            .saturating_sub(tick())
            .max(USER_TIMER_MINIMUM as u64);
        unsafe {
            SetTimer(self.hwnd, PAUSE_TIMER, delay as u32, None);
        }
    }
}

fn until_midnight_ms() -> Option<u64> {
    const DAY_TICKS: u64 = 864_000_000_000;
    let ticks =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    unsafe {
        let local = GetLocalTime();
        let mut date = FILETIME::default();
        SystemTimeToFileTime(&local, &mut date).ok()?;
        let midnight = (ticks(date) / DAY_TICKS + 1) * DAY_TICKS;
        let date = FILETIME {
            dwLowDateTime: midnight as u32,
            dwHighDateTime: (midnight >> 32) as u32,
        };
        let mut local_midnight = SYSTEMTIME::default();
        let mut utc_midnight = SYSTEMTIME::default();
        FileTimeToSystemTime(&date, &mut local_midnight).ok()?;
        TzSpecificLocalTimeToSystemTimeEx(None, &local_midnight, &mut utc_midnight).ok()?;
        let mut end = FILETIME::default();
        SystemTimeToFileTime(&utc_midnight, &mut end).ok()?;
        Some(
            ticks(end)
                .saturating_sub(ticks(GetSystemTimeAsFileTime()))
                .div_ceil(10_000),
        )
    }
}

fn app_icon() -> HICON {
    static ICON: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    HICON(*ICON.get_or_init(|| load_app_icon(32, 32).0 as usize) as *mut _)
}

fn load_app_icon(width: i32, height: i32) -> HICON {
    unsafe {
        let data = include_bytes!("../../packaging/Assets/Square44x44Logo.png");
        CreateIconFromResourceEx(data, true, 0x0003_0000, width, height, IMAGE_FLAGS(0))
            .or_else(|_| LoadIconW(None, IDI_INFORMATION))
            .unwrap_or_default()
    }
}

unsafe fn tray_popup(hwnd: HWND, recent: bool) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    const RECENT_FIRST: usize = 100;
    let mut recent_ids = [0; RECENT_LIMIT];
    APP.with_borrow(|state| {
        let Some(app) = state.as_ref() else {
            return;
        };
        let entry = |id, label: &str, flags| {
            let label = wide(label);
            let _ = AppendMenuW(menu, MF_STRING | flags, id, PCWSTR(label.as_ptr()));
        };
        let add = |id, label: Text| entry(id, label.get(app.language), MENU_ITEM_FLAGS(0));
        let separator = || {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        };
        if recent {
            if app.recent.is_empty() {
                entry(0, design::RECENT_EMPTY.get(app.language), MF_GRAYED);
            } else {
                for (index, item) in app.recent.iter().enumerate() {
                    recent_ids[index] = item.id;
                    let body = if item.body.is_empty() {
                        design::HIDDEN_BODY.get(app.language)
                    } else {
                        &item.body
                    };
                    let body: String = body
                        .chars()
                        .take(48)
                        .map(|ch| if ch.is_control() { ' ' } else { ch })
                        .collect();
                    let label = format!("{} · {body}", item.app).replace('&', "&&");
                    entry(RECENT_FIRST + index, &label, MENU_ITEM_FLAGS(0));
                }
                add(7, design::RECENT_READ);
            }
            separator();
            add(1, design::HEADING);
        } else {
            add(1, design::HEADING);
            add(2, design::DEMO_LABEL);
            if app.paused {
                add(3, design::RESUME_LABEL);
            } else {
                add(5, design::PAUSE_HOUR);
                add(6, design::PAUSE_TODAY);
                add(3, design::PAUSE_UNTIL_RESUMED);
            }
            separator();
            add(4, design::QUIT_LABEL);
        }
    });
    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let target = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    let mut flags = TPM_RIGHTBUTTON | TPM_RETURNCMD;
    if let Ok(bounds) = Shell_NotifyIconGetRect(&target) {
        cursor.x = bounds.right;
        cursor.y = bounds.top;
        flags |= TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_WORKAREA;
    }
    let _ = SetForegroundWindow(hwnd);
    let command = TrackPopupMenu(menu, flags, cursor.x, cursor.y, 0, hwnd, None).0 as usize;
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    let (msg, argument) = match command {
        1 => (OPEN_SETTINGS, 0),
        2 => (SEND_DEMO, 0),
        3 => (TOGGLE_PAUSE, 0),
        4 => (WM_CLOSE, 0),
        5 => (TIMED_PAUSE, 1),
        6 => (TIMED_PAUSE, 2),
        7 => (RECENT_READ, 0),
        id if (RECENT_FIRST..RECENT_FIRST + RECENT_LIMIT).contains(&id) => {
            (RECENT_OPEN, recent_ids[id - RECENT_FIRST] as usize)
        }
        _ => return,
    };
    let _ = PostMessageW(hwnd, msg, WPARAM(argument), LPARAM(0));
}

impl Drop for App {
    fn drop(&mut self) {
        self.clear();
        if !self.panel.is_invalid() {
            unsafe {
                let _ = DestroyWindow(self.panel);
            }
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.tray);
        }
    }
}

unsafe extern "system" fn foreground_event(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let window = APP.with(|state| {
        state
            .try_borrow()
            .ok()
            .and_then(|state| state.as_ref().map(|app| app.hwnd))
    });
    if let Some(hwnd) = window {
        let _ = PostMessageW(hwnd, FOREGROUND_CHANGED, WPARAM(0), LPARAM(0));
    }
}

fn tick() -> u64 {
    unsafe { GetTickCount64() }
}
fn trim() {
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

fn earlier(next: &mut Option<u64>, candidate: Option<u64>) {
    if let Some(candidate) = candidate {
        *next = Some(next.map_or(candidate, |now| now.min(candidate)));
    }
}

fn read_config() -> Config {
    read_dword(REGISTRY, PREFERENCES)
        .and_then(Config::decode)
        .unwrap_or_default()
}

fn write_preference(name: PCWSTR, value: u32) -> bool {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            REGISTRY,
            name,
            REG_DWORD.0,
            Some(ptr::from_ref(&value).cast()),
            size_of::<u32>() as u32,
        ) == ERROR_SUCCESS
    }
}

fn light_theme(theme: Theme) -> bool {
    match theme {
        Theme::Light => true,
        Theme::Dark => false,
        Theme::System => {
            read_dword(
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("AppsUseLightTheme"),
            )
            .unwrap_or(1)
                != 0
        }
    }
}

fn read_dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(ptr::from_mut(&mut data).cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS && size == size_of::<u32>() as u32).then_some(data)
}

fn read_point(name: PCWSTR) -> Option<Point> {
    let mut value = 0u64;
    let mut size = size_of::<u64>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            REGISTRY,
            name,
            RRF_RT_REG_QWORD,
            None,
            Some(ptr::from_mut(&mut value).cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS && size == size_of::<u64>() as u32).then_some(Point {
        x: value as i32,
        y: (value >> 32) as i32,
    })
}

fn animations_enabled() -> bool {
    let mut enabled = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(ptr::from_mut(&mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    enabled.as_bool()
}

struct Display {
    number: u32,
    monitor: HMONITOR,
    primary: bool,
}

fn displays() -> Vec<Display> {
    let mut displays = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_display),
            LPARAM(ptr::from_mut(&mut displays) as isize),
        );
    }
    displays.sort_unstable_by_key(|display: &Display| display.number);
    displays
}

unsafe extern "system" fn collect_display(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
        let name = String::from_utf16_lossy(&info.szDevice);
        let number = name
            .trim_end_matches('\0')
            .strip_prefix(r"\\.\DISPLAY")
            .and_then(|suffix| suffix.parse().ok());
        if let Some(number) = number {
            let displays = &mut *(data.0 as *mut Vec<Display>);
            displays.push(Display {
                number,
                monitor,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
    }
    BOOL(1)
}

fn display_index(displays: &[Display], number: u32) -> Option<usize> {
    displays
        .iter()
        .position(|display| display.number == number)
        .or_else(|| displays.iter().position(|display| display.primary))
        .or_else(|| (!displays.is_empty()).then_some(0))
}

#[cfg(test)]
#[test]
fn notification_display_prefers_the_saved_number_then_the_primary() {
    let displays = [
        Display {
            number: 1,
            monitor: HMONITOR::default(),
            primary: false,
        },
        Display {
            number: 2,
            monitor: HMONITOR::default(),
            primary: true,
        },
    ];
    assert_eq!(
        display_index(&displays, design::DEFAULT_DISPLAY as u32),
        Some(0)
    );
    assert_eq!(display_index(&displays, 2), Some(1));
    assert_eq!(display_index(&displays, 3), Some(1));
    assert_eq!(display_index(&displays[..1], 2), Some(0));
    assert_eq!(display_index(&[], 1), None);
}

fn notification_monitor(number: u32) -> HMONITOR {
    if number == POINTER_DISPLAY {
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_ok() {
            return unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
        }
    }
    if matches!(number, PRIMARY_DISPLAY | POINTER_DISPLAY) {
        return unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    }
    let displays = displays();
    display_index(&displays, number).map_or_else(
        || unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) },
        |index| displays[index].monitor,
    )
}

fn point_with_offset(work: Rect, offset: Point) -> Point {
    Point {
        x: work.left.saturating_add(offset.x),
        y: work.top.saturating_add(offset.y),
    }
}

fn monitor_area(monitor: HMONITOR) -> Option<(Rect, u32)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let (mut dpi, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
        let mut work = info.rcWork;
        if info.dwFlags & MONITORINFOF_PRIMARY != 0 {
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(ptr::from_mut(&mut work).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        for edge in [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM] {
            let mut bar = APPBARDATA {
                cbSize: size_of::<APPBARDATA>() as u32,
                uEdge: edge as u32,
                rc: info.rcMonitor,
                ..Default::default()
            };
            let handle = HWND(SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut bar) as *mut _);
            if handle.is_invalid() {
                continue;
            }
            let mut area = RECT::default();
            let inset = GetWindowRect(handle, &mut area)
                .ok()
                .map(|()| {
                    if edge == ABE_LEFT || edge == ABE_RIGHT {
                        area.right - area.left
                    } else {
                        area.bottom - area.top
                    }
                })
                .filter(|inset| *inset > 3)
                .unwrap_or_else(|| px(48, dpi))
                .min(px(120, dpi));
            match edge {
                ABE_LEFT => work.left = work.left.max(info.rcMonitor.left + inset),
                ABE_TOP => work.top = work.top.max(info.rcMonitor.top + inset),
                ABE_RIGHT => work.right = work.right.min(info.rcMonitor.right - inset),
                _ => work.bottom = work.bottom.min(info.rcMonitor.bottom - inset),
            }
        }
        Some((
            Rect {
                left: work.left,
                top: work.top,
                right: work.right,
                bottom: work.bottom,
            },
            dpi,
        ))
    }
}

fn quiet() -> bool {
    if dnd::active() {
        return true;
    }
    unsafe {
        // BUSY can also be reported for a normal maximized window. Check the foreground geometry.
        if SHQueryUserNotificationState().is_ok_and(|state| {
            matches!(
                state,
                QUNS_NOT_PRESENT
                    | QUNS_RUNNING_D3D_FULL_SCREEN
                    | QUNS_PRESENTATION_MODE
                    | QUNS_QUIET_TIME
            )
        }) {
            return true;
        }
        if FocusSessionManager::IsSupported().unwrap_or(false)
            && FocusSessionManager::GetDefault()
                .and_then(|manager| manager.IsFocusActive())
                .unwrap_or(false)
        {
            return true;
        }
        let foreground = GetForegroundWindow();
        if foreground.is_invalid()
            || foreground == GetShellWindow()
            || foreground == GetDesktopWindow()
            || IsZoomed(foreground).as_bool()
        {
            return false;
        }
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut window = RECT::default();
        if GetWindowRect(foreground, &mut window).is_err()
            || !GetMonitorInfoW(
                MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
            .as_bool()
        {
            return false;
        }
        let screen = monitor.rcMonitor;
        window.left <= screen.left
            && window.top <= screen.top
            && window.right >= screen.right
            && window.bottom >= screen.bottom
    }
}

fn export_media(directory: &Path) -> i32 {
    let export = || -> std::result::Result<(), Box<dyn std::error::Error>> {
        std::fs::create_dir_all(directory)?;
        export_stack_frames(directory, false)?;
        export_stack_frames(directory, true)?;
        let canvas = render::Canvas::new()?;
        for (index, config) in [
            Config::default(),
            Config {
                width: 220,
                ..Config::default()
            },
            Config {
                width: 420,
                ..Config::default()
            },
            Config {
                single: false,
                ..Config::default()
            },
            Config {
                opacity: 65,
                ..Config::default()
            },
        ]
        .into_iter()
        .enumerate()
        {
            for sample in 0..4 {
                let place = Placement {
                    x: 0,
                    y: 0,
                    width: config.width,
                    height: config.height(),
                };
                canvas
                    .paint(
                        place,
                        96,
                        render::CardStyle::new(config, false),
                        &Notice::sample(sample, Language::Chinese),
                    )?
                    .export(&directory.join(format!("card-{index}-{sample}.bgra")))?;
            }
        }
        let config = Config::default();
        let mut sample = Notice::sample(0, Language::Chinese);
        sample.app = "Windows PowerShell".into();
        let place = core::placement(config, media_work_area(), 96, 0);
        canvas
            .paint(place, 96, render::CardStyle::new(config, false), &sample)?
            .export(&directory.join("card-system-demo.bgra"))?;
        unsafe {
            register_classes();
            settings::export_media(directory, &canvas)?;
        }
        Ok(())
    };
    match export() {
        Ok(()) => 0,
        Err(error) => {
            let _ = std::fs::write(directory.join("error.txt"), error.to_string());
            1
        }
    }
}

fn media_work_area() -> Rect {
    Rect {
        left: 0,
        top: 0,
        right: 960,
        bottom: 506,
    }
}

fn export_stack_frames(directory: &Path, hover_demo: bool) -> std::io::Result<()> {
    use std::io::{BufWriter, Write};

    let name = if hover_demo { "hover.csv" } else { "stack.csv" };
    let mut frames = BufWriter::new(std::fs::File::create(directory.join(name))?);
    let config = Config::default();
    let work = media_work_area();
    let mut arrivals = [300, 1000, 1700, 2500].into_iter().enumerate().peekable();
    let mut cards: Vec<(usize, Lifetime)> = Vec::with_capacity(LIMIT);
    let mut pending = None;
    let end = if hover_demo { 8350 } else { 7500 };
    for now in (0..=end).step_by(50) {
        cards.retain_mut(|(_, life)| !life.frame(now, true).done);
        if hover_demo {
            if let Some((_, life)) = cards.iter_mut().find(|(sample, _)| *sample == 0) {
                life.hover(now, (2050..5300).contains(&now));
            }
            if now == 5800 {
                cards.retain(|(sample, _)| *sample != 3);
            }
        }
        if arrivals.peek().is_some_and(|&(_, time)| time == now) {
            pending = arrivals.next().map(|(index, _)| index);
            if cards.len() == LIMIT {
                if let Some((_, life)) = cards.iter_mut().rev().find(|(_, life)| !life.is_hovered())
                {
                    life.evict(now);
                }
            }
        }
        if cards.len() < LIMIT {
            if let Some(index) = pending.take() {
                cards.insert(0, (index, Lifetime::new(now, config.duration_ms())));
            }
        }
        write!(frames, "{now}")?;
        let hovered = cards.iter().position(|(_, life)| life.is_hovered());
        let slots = core::stack_slots(hovered.map(|index| (index, LIMIT - 1)));
        for (index, (sample, life)) in cards.iter_mut().enumerate().rev() {
            let place = core::placement(config, work, 96, slots[index]);
            let frame = life.frame(now, true);
            let y = if hovered.is_some() {
                place.y
            } else {
                place.y + (frame.slide * 10.0).round() as i32
            };
            write!(frames, ",{sample},{},{y},{}", place.x, frame.alpha)?;
        }
        writeln!(frames)?;
    }
    frames.flush()
}
