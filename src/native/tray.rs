//! Tray callbacks may arrive synchronously while the shell is processing
//! another call. Keep input classification independent of the App borrow.
use super::*;
use std::cell::Cell;

#[derive(Clone, Copy)]
enum Click {
    Idle,
    Pending(u64),
    // Stay consumed until release even if the user holds the second press.
    SecondDown,
    Consumed(u64),
}

#[derive(Clone, Copy)]
enum Command {
    Recent,
    Settings { status: bool },
    Menu,
}

thread_local! {
    static CLICK: Cell<Click> = const { Cell::new(Click::Idle) };
    static COMMAND: Cell<Option<Command>> = const { Cell::new(None) };
}

fn cancel(hwnd: HWND) {
    if matches!(CLICK.replace(Click::Idle), Click::Pending(_)) {
        unsafe {
            let _ = KillTimer(hwnd, TRAY_CLICK_TIMER);
        }
    }
}

pub(super) fn reset(hwnd: HWND) {
    cancel(hwnd);
    COMMAND.set(None);
}

fn queue(hwnd: HWND, command: Command) {
    let previous = COMMAND.replace(Some(command));
    if let Some(Command::Settings { status }) = previous {
        // Duplicate presses and trailing select events cannot replace a restore.
        COMMAND.set(Some(Command::Settings {
            status: status || matches!(command, Command::Settings { status: true }),
        }));
    }
    if previous.is_none() {
        unsafe {
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}

pub(super) fn settings(hwnd: HWND, status: bool) {
    if matches!(CLICK.get(), Click::Pending(_)) {
        cancel(hwnd);
    }
    queue(hwnd, Command::Settings { status });
}

pub(super) fn input(hwnd: HWND, event: u32) {
    if !matches!(
        event,
        WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_LBUTTONDBLCLK
            | NIN_SELECT
            | NIN_KEYSELECT
            | WM_RBUTTONUP
            | WM_CONTEXTMENU
    ) {
        return;
    }
    let now = tick();
    let delay = unsafe { GetDoubleClickTime() }.max(1);
    let until = now + u64::from(delay);
    let second = matches!(CLICK.get(), Click::Pending(deadline) if now <= deadline);
    match event {
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            cancel(hwnd);
            queue(hwnd, Command::Menu);
        }
        NIN_KEYSELECT => {
            cancel(hwnd);
            queue(hwnd, Command::Recent);
        }
        WM_LBUTTONDBLCLK
            if matches!(CLICK.get(), Click::SecondDown)
                || matches!(CLICK.get(), Click::Consumed(deadline) if now <= deadline) => {}
        WM_LBUTTONDBLCLK | WM_LBUTTONDOWN if event == WM_LBUTTONDBLCLK || second => {
            cancel(hwnd);
            CLICK.set(Click::SecondDown);
            settings(hwnd, false);
        }
        WM_LBUTTONDOWN => cancel(hwnd),
        WM_LBUTTONUP | NIN_SELECT if matches!(CLICK.get(), Click::SecondDown) => {
            CLICK.set(Click::Consumed(until));
        }
        WM_LBUTTONUP | NIN_SELECT => {
            // Version 4 can send both messages for one mouse release.
            if matches!(CLICK.get(), Click::Pending(_))
                || matches!(CLICK.get(), Click::Consumed(deadline) if now <= deadline)
            {
                return;
            }
            if unsafe { SetTimer(hwnd, TRAY_CLICK_TIMER, delay, None) } != 0 {
                CLICK.set(Click::Pending(until));
            } else {
                CLICK.set(Click::Consumed(until));
                queue(hwnd, Command::Recent);
            }
        }
        _ => {}
    }
}

pub(super) fn timeout(hwnd: HWND) {
    // KillTimer doesn't retract WM_TIMER messages already in the queue.
    if matches!(CLICK.get(), Click::Pending(deadline) if tick() >= deadline) {
        cancel(hwnd);
        queue(hwnd, Command::Recent);
    }
}

pub(super) unsafe fn dispatch(hwnd: HWND) {
    let Some(command) = COMMAND.take() else {
        return;
    };
    if !IsWindow(hwnd).as_bool() {
        return;
    }
    match command {
        Command::Menu => tray_popup(hwnd),
        Command::Recent => APP.with_borrow_mut(|state| {
            if let Some(app) = state {
                app.open_recent();
            }
        }),
        Command::Settings { status } => restore(hwnd, status),
    }
}

unsafe fn restore(controller: HWND, status: bool) {
    let Some((existing, initial)) =
        APP.with_borrow_mut(|state| state.as_mut().map(App::prepare_settings))
    else {
        return;
    };
    // CreateWindowEx, ShowWindow and foreground activation can all reenter
    // the window procedure. No App reference crosses those calls.
    let panel = if let Some(initial) = initial {
        let Ok(panel) = settings::show(initial) else {
            let _ = MessageBeep(MB_ICONWARNING);
            return;
        };
        if !IsWindow(controller).as_bool() {
            let _ = DestroyWindow(panel);
            return;
        }
        APP.with_borrow_mut(|state| {
            if let Some(app) = state {
                app.panel = panel;
            }
        });
        panel
    } else {
        existing
    };
    if !IsWindow(panel).as_bool() {
        return;
    }
    if IsIconic(panel).as_bool() {
        let _ = ShowWindow(panel, SW_RESTORE);
    } else if !IsWindowVisible(panel).as_bool() {
        let _ = ShowWindow(panel, SW_SHOW);
    }
    if !IsWindow(panel).as_bool() {
        return;
    }
    let _ = SetForegroundWindow(panel);
    if status {
        let _ = PostMessageW(panel, settings::SHOW_STATUS, WPARAM(0), LPARAM(0));
    }
    // Permission queries can pump COM messages. Refresh after the window
    // is visible, and skip them if the user already minimized it again.
    let _ = PostMessageW(
        controller,
        REFRESH_SETTINGS,
        WPARAM(panel.0 as usize),
        LPARAM(0),
    );
}
