mod dnd;
mod icon;
mod listener;
mod notification_center;
mod popover;
mod position_picker;
#[cfg(feature = "preview")]
mod readme;
mod render;
mod rules;
mod settings;
mod stack_window;
mod startup;
mod tray;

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
            SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime},
            Threading::{CreateMutexW, GetCurrentProcess, ReleaseMutex, WaitForSingleObject},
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
use listener::{Listener, Notice};

const CLASS: PCWSTR = w!("GMsg.Controller.1");
#[cfg(feature = "preview")]
const NAME: PCWSTR = w!("GMsg 体验版 10");
#[cfg(not(feature = "preview"))]
const NAME: PCWSTR = w!("GMsg");
#[cfg(feature = "preview")]
const PORTABLE_CONTROLLER: PCWSTR = w!("GMsg.Preview.Current");
#[cfg(not(feature = "preview"))]
const PORTABLE_CONTROLLER: PCWSTR = w!("GMsg.Portable");
const PACKAGED_CONTROLLER: PCWSTR = w!("GMsg.Packaged");
// Preserve preferences written by previous releases.
#[cfg(feature = "preview")]
const REGISTRY: PCWSTR = w!("Software\\GlanceNotifyPreviewCurrent");
#[cfg(not(feature = "preview"))]
const REGISTRY: PCWSTR = w!("Software\\GlanceNotify");
const PREFERENCES: PCWSTR = w!("Preferences");
const LANGUAGE: PCWSTR = w!("Language");
const CUSTOM_POSITION: PCWSTR = w!("CustomPosition");
const CUSTOM_OFFSET: PCWSTR = w!("CustomPositionOffset");
const NOTIFICATION_DISPLAY: PCWSTR = w!("NotificationDisplay");
const CARD_OPTIONS: PCWSTR = w!("CardOptions");
const TIMER: usize = 1;
const PAUSE_TIMER: usize = 2;
const TRAY_CLICK_TIMER: usize = 3;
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
const NAVIGATION_FINISHED: u32 = WM_APP + 18;
const POSITION_PICKED: u32 = WM_APP + 19;
const LANGUAGE_CHANGED: u32 = WM_APP + 21;
const DISPLAY_CHANGED: u32 = WM_APP + 24;
const CARD_OPTIONS_CHANGED: u32 = WM_APP + 25;
const TIMED_PAUSE: u32 = WM_APP + 26;
const RECENT_READ: u32 = WM_APP + 27;
const RECENT_OPEN: u32 = WM_APP + 28;
const POPUP_ACTION: u32 = WM_APP + 29;
const RULES_UPDATED: u32 = WM_APP + 30;
const SAVED: u32 = WM_APP + 31;
const REFRESH_SETTINGS: u32 = WM_APP + 33;
const RECENT_LIMIT: usize = 8;
const PRIMARY_DISPLAY: u32 = 0x7fff_fffe;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    // A nested COM dispatch can run while App is borrowed. Each of these
    // signals has one producer slot or drains a bounded inbox.
    static DEFERRED: std::cell::Cell<Deferred> = std::cell::Cell::new(Deferred::default());
}

#[derive(Default, Clone, Copy)]
struct Deferred {
    notices: bool,
    navigation: Option<(WPARAM, LPARAM)>,
    closed: Option<WPARAM>,
}

impl Deferred {
    fn retain(msg: u32, w: WPARAM, l: LPARAM) -> bool {
        let mut queue = DEFERRED.get();
        match msg {
            NEW_NOTICE => queue.notices = true,
            NAVIGATION_FINISHED => queue.navigation = Some((w, l)),
            CLOSED_SETTINGS => queue.closed = Some(w),
            _ => return false,
        }
        DEFERRED.set(queue);
        true
    }

    unsafe fn dispatch(hwnd: HWND) {
        let pending = DEFERRED.take();
        if let Some(w) = pending.closed {
            let _ = SendMessageW(hwnd, CLOSED_SETTINGS, w, LPARAM(0));
        }
        if let Some((w, l)) = pending.navigation {
            let _ = SendMessageW(hwnd, NAVIGATION_FINISHED, w, l);
        }
        if pending.notices {
            let _ = SendMessageW(hwnd, NEW_NOTICE, WPARAM(0), LPARAM(0));
        }
    }
}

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
            #[cfg(feature = "preview")]
            "--export-readme" => args
                .next()
                .map(|path| i32::from(readme::export(Path::new(&path)).is_err()))
                .unwrap_or(2),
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

// Serialize discovery and creation, not the message loop. Keep the package,
// portable and preview controllers separate because their permissions differ.
struct StartupGate(HANDLE);

impl StartupGate {
    unsafe fn enter() -> Result<Self> {
        let handle = CreateMutexW(None, false, w!("Local\\GMsg.Controller.Startup"))?;
        match WaitForSingleObject(handle, 5000) {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(handle)),
            status => {
                let error = if status == WAIT_TIMEOUT {
                    windows::core::Error::from_hresult(ERROR_TIMEOUT.to_hresult())
                } else {
                    windows::core::Error::from_win32()
                };
                let _ = CloseHandle(handle);
                Err(error)
            }
        }
    }
}

impl Drop for StartupGate {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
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
    let gate = StartupGate::enter()?;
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
    // Posted commands wait in the queue until App is initialized.
    drop(gate);
    APP.with_borrow_mut(|state| *state = Some(App::new(hwnd)));
    if action != 0 {
        let _ = PostMessageW(hwnd, action, WPARAM(0), LPARAM(0));
    }
    let mut message = MSG::default();
    loop {
        // Only the outer pump runs tray commands. Nested Win32/COM callbacks
        // may queue another command, but never borrow App during a restore.
        Deferred::dispatch(hwnd);
        tray::dispatch(hwnd);
        let status = GetMessageW(&mut message, None, 0, 0).0;
        if status <= 0 {
            break;
        }
        let panel = APP.with_borrow(|app| app.as_ref().map(|app| app.panel).unwrap_or_default());
        if !panel.is_invalid() && matches!(message.message, WM_MOUSEMOVE | WM_MOUSELEAVE) {
            settings::pointer_message(panel, &message);
        }
        if !panel.is_invalid() && settings::composer_key(panel, &message) {
            continue;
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
    let classes: [(PCWSTR, WNDPROC, HBRUSH); 6] = [
        (popover::CLASS, Some(popover::procedure), HBRUSH::default()),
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
            HBRUSH::default(),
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
        tray::input(hwnd, lparam.0 as u16 as u32);
        return LRESULT(0);
    }
    if msg == WM_TIMER && wparam.0 == TRAY_CLICK_TIMER {
        tray::timeout(hwnd);
        return LRESULT(0);
    }
    if msg == OPEN_SETTINGS {
        tray::settings(hwnd, false);
        return LRESULT(0);
    }
    let handled = APP.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            if Deferred::retain(msg, wparam, lparam) {
                let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
                return true;
            }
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
        WM_SETCURSOR
            if GetWindowLongW(hwnd, GWL_EXSTYLE) & WS_EX_TRANSPARENT.0 as i32 == 0
                && hand_cursor(hwnd, wparam, lparam) =>
        {
            LRESULT(1)
        }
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

// WM_SETCURSOR is also forwarded to parents. Only claim our own client area.
unsafe fn hand_cursor(hwnd: HWND, target: WPARAM, hit: LPARAM) -> bool {
    if target.0 != hwnd.0 as usize
        || hit.0 as u16 != HTCLIENT as u16
        || !IsWindowEnabled(hwnd).as_bool()
    {
        return false;
    }
    let Ok(cursor) = LoadCursorW(None, IDC_HAND) else {
        return false;
    };
    SetCursor(cursor);
    true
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
    born: u64,
    history: VecDeque<String>,
    expanded_text: Option<String>,
    measured: Option<(i32, u32, render::CardStyle, i32)>,
    bar_pixels: Vec<u32>,
    bar: i32,
    filler: bool,
    surface: Option<(i32, i32, u32, render::CardStyle, render::Bitmap)>,
    presented: Option<(i32, i32, u8)>,
    left_down: bool,
    arrivals: u16,
    latest_arrival: u64,
    merged_events: [u64; LIMIT],
}

impl Card {
    fn new(owner: HWND, notice: Notice, now: u64, preview: bool) -> Result<Self> {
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
            arrivals: 1,
            notice,
            born: now,
            history: VecDeque::new(),
            expanded_text: None,
            measured: None,
            bar_pixels: Vec::new(),
            bar: 0,
            filler: false,
            surface: None,
            presented: None,
            left_down: false,
            latest_arrival: now,
            merged_events: [0; LIMIT],
        })
    }

    fn height(
        &mut self,
        canvas: &render::Canvas,
        width: i32,
        dpi: u32,
        style: render::CardStyle,
    ) -> i32 {
        if let Some((w, d, s, h)) = self.measured {
            if (w, d, s) == (width, dpi, style) {
                return h;
            }
        }
        let body = self.expanded_text.as_deref().unwrap_or(&self.notice.body);
        let height = canvas.height(style, &self.notice, body, width, dpi);
        self.measured = Some((width, dpi, style, height));
        height
    }

    fn present(
        &mut self,
        canvas: &render::Canvas,
        place: Placement,
        dpi: u32,
        style: render::CardStyle,
        alpha: u8,
        progress: i32,
        accent: u32,
        expanded: bool,
    ) -> Result<()> {
        let key = (place.width, place.height, dpi, style);
        let repaint = self
            .surface
            .as_ref()
            .is_none_or(|(w, h, d, s, _)| (*w, *h, *d, *s) != key);
        if repaint {
            let bitmap = match self.surface.take() {
                Some((w, h, d, _, b)) if (w, h, d) == (key.0, key.1, key.2) => b,
                _ => render::Bitmap::new(place.width, place.height)?,
            };
            let body = if expanded {
                self.expanded_text.as_deref()
            } else {
                None
            };
            canvas.paint_body(
                &bitmap,
                place,
                dpi,
                style,
                &self.notice,
                body.unwrap_or(&self.notice.body),
            )?;
            self.surface = Some((key.0, key.1, key.2, style, bitmap));
            self.bar_pixels.clear();
        }
        let frame = (place.x, place.y, alpha);
        if repaint || self.presented != Some(frame) || self.bar != progress {
            if let Some((_, _, _, _, surface)) = self.surface.as_mut() {
                if progress != 0 || (!repaint && self.bar != 0) {
                    surface.progress(&mut self.bar_pixels, dpi, progress, accent);
                }
                surface.present(self.hwnd, frame.0, frame.1, alpha)?;
            }
            if self.presented.is_none() {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                self.born = tick();
            }
            self.bar = progress;
            self.presented = Some(frame);
        }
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
    target: Option<listener::Destination>,
    id: u32,
    app: String,
    body: String,
    sender: String,
    time: String,
}

impl Recent {
    fn from_notice(id: u32, notice: &Notice, hide_body: bool) -> Self {
        Self {
            id,
            target: notice.destination(),
            app: notice.app.clone(),
            sender: notice.rule_sender().into(),
            body: if hide_body {
                String::new()
            } else if notice.title.is_empty() {
                notice.body.clone()
            } else {
                format!("{} · {}", notice.title, notice.body)
            },
            time: unsafe {
                let time = GetLocalTime();
                format!("{:02}:{:02}", time.wHour, time.wMinute)
            },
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
    persisted: Config,
    custom_offset: Option<Point>,
    persisted_offset: Option<Point>,
    listener: Option<Listener>,
    dnd_watch: Option<dnd::Watch>,
    startup: startup::State,
    access_state: settings::Access,
    paused: bool,
    pause_until: Option<u64>,
    canvas: Option<render::Canvas>,
    clock: core::stack::Clock,
    hovered: HWND,
    popup: HWND,
    menu_card: HWND,
    tray_open: bool,
    reorder: bool,
    cards: [Option<Card>; LIMIT],
    recent: VecDeque<Recent>,
    recent_sequence: u32,
    rules: Vec<rules::Rule>,
    last_sender: String,
    icon_job: Option<IconJob>,
    navigation: notification_center::Navigator,
    pending: VecDeque<Notice>,
    preview: Option<Card>,
    preview_end: Option<u64>,
    area: Option<(Rect, u32)>,
    motion: bool,
    hooked: HWINEVENTHOOK,
    tray: NOTIFYICONDATAW,
    tray_badge: Option<(bool, usize, Language)>,
    taskbar_created: u32,
    sample: usize,
}

impl App {
    fn new(hwnd: HWND) -> Self {
        let mut config = read_config();
        let display = read_dword(REGISTRY, NOTIFICATION_DISPLAY)
            .filter(|&number| number > 0 && number <= PRIMARY_DISPLAY)
            .unwrap_or(PRIMARY_DISPLAY);
        let card_options = read_dword(REGISTRY, CARD_OPTIONS)
            .and_then(CardOptions::decode)
            .unwrap_or_else(|| {
                let mut options = CardOptions::default();
                if cfg!(feature = "preview") {
                    options.limit = LIMIT;
                }
                options
            });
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
            persisted: config,
            custom_offset,
            persisted_offset,
            listener: None,
            dnd_watch: dnd::Watch::new(hwnd),
            startup: startup::State::Unavailable,
            access_state: settings::Access::Preview,
            paused: false,
            pause_until: None,
            canvas: None,
            clock: Default::default(),
            hovered: HWND::default(),
            popup: HWND::default(),
            menu_card: HWND::default(),
            tray_open: false,
            reorder: false,
            cards: [const { None }; LIMIT],
            recent: VecDeque::new(),
            recent_sequence: 0,
            rules: rules::read(),
            last_sender: String::new(),
            icon_job: None,
            navigation: notification_center::Navigator::default(),
            pending: VecDeque::new(),
            preview: None,
            preview_end: None,
            area: None,
            motion: animations_enabled(),
            hooked: HWINEVENTHOOK::default(),
            tray: NOTIFYICONDATAW::default(),
            tray_badge: None,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            sample: 0,
        };
        app.add_tray();
        app.refresh_access();
        trim();
        app
    }

    fn message(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        if self.pause_until.is_some_and(|deadline| tick() >= deadline) {
            self.set_pause(false, None);
        }
        match msg {
            WM_CLOSE => unsafe {
                self.navigation.cancel();
                tray::reset(self.hwnd);
                self.dismiss_popup();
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
                self.dismiss_popup();
                if msg != WM_DISPLAYCHANGE {
                    self.update_appearance();
                }
                self.motion = animations_enabled();
                self.area = None;
                self.suppress_existing();
            }
            REFRESH_SETTINGS
                if self.panel.0 as usize == wparam.0
                    && unsafe { IsWindow(self.panel).as_bool() } =>
            {
                if self.access_state != settings::Access::Waiting {
                    self.refresh_access();
                }
                if Listener::packaged() {
                    self.request_startup(false);
                }
            }
            SEND_DEMO => {
                if self.paused
                    || dnd::active()
                    || matches!(
                        self.access_state,
                        settings::Access::NeedsConsent
                            | settings::Access::Denied
                            | settings::Access::Retry
                    )
                {
                    tray::settings(self.hwnd, true);
                } else {
                    let notice = Notice::sample([0, 4, 1, 2, 3][self.sample % 5], self.language);
                    self.sample = self.sample.wrapping_add(1);
                    self.push(notice);
                }
            }
            POPUP_ACTION => self.popup_action(HWND(wparam.0 as *mut _), lparam.0),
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
            RECENT_OPEN => {
                let id = wparam.0 as u32;
                if let Some(target) = self
                    .recent
                    .iter()
                    .find(|r| r.id == id)
                    .and_then(|r| r.target.clone())
                {
                    self.navigation.open(
                        self.hwnd,
                        target,
                        notification_center::Origin::Recent(id),
                    );
                }
            }
            RECENT_READ => {
                self.recent = VecDeque::new();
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
            NEW_NOTICE => self.notifications(),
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
            DISPLAY_CHANGED if wparam.0 as u32 != 0 => {
                self.display = wparam.0 as u32;
                self.area = None;
                self.persist();
                self.live_preview();
            }
            CARD_OPTIONS_CHANGED => {
                if let Some(options) = CardOptions::decode(wparam.0 as u32) {
                    let preview = options.hide_body != self.card_options.hide_body;
                    let grow = options.limit > self.card_options.limit;
                    self.card_options = options;
                    if options.hide_body {
                        self.dismiss_popup();
                        for item in &mut self.recent {
                            item.body = String::new();
                        }
                    }
                    if grow && !self.clock.held {
                        self.fill_samples(tick());
                    }
                    self.persist();
                    self.refresh();
                    if preview {
                        self.live_preview();
                    }
                }
            }
            CHANGED => {
                if let Some(config) = Config::decode(wparam.0 as u32) {
                    let anchor_changed = self.config.anchor != config.anchor;
                    let theme_changed = self.config.theme != config.theme;
                    self.config = config;
                    if theme_changed {
                        self.update_appearance();
                    }
                    if lparam.0 != 1 {
                        self.persist();
                    }
                    if lparam.0 == 2 && self.config.anchor != Anchor::Custom && anchor_changed {
                        self.live_preview();
                    } else {
                        self.refresh();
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
                self.live_preview();
            }
            CLOSED_SETTINGS
                if wparam.0 == self.panel.0 as usize
                    && !unsafe { IsWindow(self.panel).as_bool() } =>
            {
                self.settings_closed();
            }
            CARD_EVENT => self.card_input(HWND(wparam.0 as *mut _), lparam.0),
            NAVIGATION_FINISHED => {
                use notification_center::Origin;
                match self.navigation.finish(self.hwnd, wparam.0, lparam.0 != 0) {
                    Some(Origin::Card(hwnd, born)) => {
                        if let Some(slot) = self.cards.iter_mut().find(|slot| {
                            slot.as_ref()
                                .is_some_and(|card| card.hwnd == hwnd && card.born == born)
                        }) {
                            *slot = None;
                            self.refresh();
                        }
                    }
                    Some(Origin::Recent(id)) => {
                        self.recent.retain(|item| item.id != id);
                        self.update_tray_tip();
                    }
                    _ => {}
                }
            }
            FOREGROUND_CHANGED => self.suppress_existing(),
            _ if msg == self.taskbar_created && msg != 0 => self.add_tray(),
            _ => return false,
        }
        true
    }

    fn prepare_settings(&mut self) -> (HWND, Option<settings::Initial>) {
        if !self.popup.is_invalid() {
            self.dismiss_popup();
            self.refresh();
        }
        if !self.panel.is_invalid() {
            if unsafe { IsWindow(self.panel).as_bool() } {
                return (self.panel, None);
            }
            self.settings_closed();
        }
        self.update_appearance();
        (
            HWND::default(),
            Some(settings::Initial {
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
            }),
        )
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
        self.update_tray_tip();
        for card in self.cards.iter_mut().flatten().chain(self.preview.as_mut()) {
            if card.notice.localize_sample(language) {
                card.surface = None;
                card.measured = None;
                card.history.clear();
                card.expanded_text = None;
            }
        }
        for notice in &mut self.pending {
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
            self.listener = Listener::new().ok();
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
            self.recent = VecDeque::new();
            self.navigation.cancel();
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
        let Some(system) = self.listener.as_ref().map(Listener::take_new) else {
            return;
        };
        if system[0].is_none() || self.paused || quiet() {
            return;
        }
        let before = self.recent_sequence;
        for notice in system.into_iter().flatten() {
            if !notice.rule_sender().is_empty() && self.last_sender != notice.rule_sender() {
                self.last_sender.clear();
                self.last_sender.push_str(notice.rule_sender());
            }
            if rules::find(&self.rules, notice.rule_sender())
                .is_some_and(|rule| rule.blocked || rule.muted(tick()))
            {
                continue;
            }
            let matches = |other| notice.is_duplicate_of(other);
            let duplicate = self.cards.iter().flatten().any(|card| {
                matches(&card.notice)
                    || card.arrivals > 1
                        && notice
                            .event_fingerprint()
                            .is_some_and(|id| card.merged_events.contains(&id))
            }) || self.pending.iter().any(matches);
            if duplicate {
                continue;
            }
            self.push(notice);
        }
        if self.recent_sequence != before {
            self.update_tray_tip();
        }
    }

    fn change_rules(
        &mut self,
        update: impl FnOnce(&mut Vec<rules::Rule>) -> bool,
        save: bool,
    ) -> bool {
        let mut next = self.rules.clone();
        if !update(&mut next) {
            return false;
        }
        if save && !rules::write(&next) {
            self.save_feedback(false);
            return false;
        }
        self.rules = next;
        if save {
            self.save_feedback(true);
        }
        if self.tray_open {
            self.dismiss_popup();
        }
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
        self.pending.retain(|notice| !blocked(notice.rule_sender()));
        for item in &mut self.recent {
            if hidden(item.sender.as_str()) {
                item.body = String::new();
            }
        }
        self.refresh();
        true
    }

    fn insert(&mut self, mut notice: Notice, now: u64) {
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
        if let Ok(card) = Card::new(self.hwnd, notice, now, false) {
            self.reorder = true;
            self.cards.rotate_right(1);
            self.cards[0] = Some(card);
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
            .take(if self.clock.expanded { LIMIT } else { 1 })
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
    }

    fn live_preview(&mut self) {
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
            self.preview = Card::new(self.hwnd, Notice::sample(0, self.language), now, true).ok();
        }
        self.preview_end =
            Some(now + self.config.duration_ms() + if self.motion { core::stack::EXIT } else { 0 });
        self.refresh();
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
        self.pending.clear();
        self.preview_end = None;
        self.release();
    }

    fn release(&mut self) {
        self.watch_foreground(false);
        self.area = None;
        self.clock = Default::default();
        self.hovered = HWND::default();
        self.close_card_menu();
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER);
        }
        self.canvas.take();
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
                self.save_feedback(false);
                return;
            }
            // Save the point before the mode so a first-time write never points to missing data.
            self.persisted_offset = Some(point);
        }
        if self.config != self.persisted && write_preference(PREFERENCES, self.config.encode()) {
            self.persisted = self.config;
        }
        self.save_feedback(
            self.card_options == self.persisted_card_options
                && self.language == self.persisted_language
                && self.display == self.persisted_display
                && self.config == self.persisted,
        );
    }
    fn save_feedback(&self, ok: bool) {
        if !self.panel.is_invalid() {
            unsafe {
                let _ = PostMessageW(self.panel, SAVED, WPARAM(ok as usize), LPARAM(0));
            }
        }
    }

    fn add_tray(&mut self) {
        tray::reset(self.hwnd);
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
            self.tray_badge = None;
        }
        self.update_tray_tip();
    }

    fn update_tray_tip(&mut self) {
        if self.tray.cbSize == 0 {
            return;
        }
        let state = (self.paused, self.recent.len(), self.language);
        if self.tray_badge == Some(state) {
            return;
        }
        let brand = if cfg!(feature = "preview") {
            "GMsg 体验版 10"
        } else {
            "GMsg"
        };
        let caption = if self.paused {
            format!("{brand} · {}", design::RESUME_LABEL.get(self.language))
        } else if self.recent.is_empty() {
            brand.to_owned()
        } else {
            format!(
                "{brand} · {} ({})",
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
            if Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                self.tray_badge = Some(state);
            }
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
        if let Some(listener) = self.listener.as_ref() {
            listener.set_paused(self.paused);
        }
        if self.paused {
            self.dismiss_popup();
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

unsafe fn tray_popup(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    APP.with_borrow_mut(|state| {
        if let Some(app) = state {
            app.dismiss_popup();
            app.tray_open = true;
            app.refresh();
        }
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
        add(1, design::HEADING);
        if app.paused {
            add(3, design::RESUME_LABEL);
        } else {
            add(5, design::PAUSE_HOUR);
            add(6, design::PAUSE_TODAY);
            add(3, design::PAUSE_UNTIL_RESUMED);
        }
        separator();
        add(2, design::SAMPLE_TEST_LABEL);
        add(7, design::UPDATES_LABEL);
        if !app.panel.is_invalid() {
            add(8, Text("隐藏窗口", "Hide window"));
        }
        separator();
        add(4, design::QUIT_LABEL);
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
    APP.with_borrow_mut(|state| {
        if let Some(app) = state {
            app.tray_open = false;
            if command == 8 && !app.panel.is_invalid() {
                let _ = PostMessageW(app.panel, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            app.refresh();
        }
    });
    let (msg, argument) = match command {
        1 => (OPEN_SETTINGS, 0),
        2 => (SEND_DEMO, 0),
        3 => (TOGGLE_PAUSE, 0),
        4 => (WM_CLOSE, 0),
        5 => (TIMED_PAUSE, 1),
        6 => (TIMED_PAUSE, 2),
        7 => (CHECK_UPDATES, 0),
        _ => return,
    };
    let _ = PostMessageW(hwnd, msg, WPARAM(argument), LPARAM(0));
}

impl Drop for App {
    fn drop(&mut self) {
        self.dismiss_popup();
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
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    1 + START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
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
    if number == PRIMARY_DISPLAY {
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
