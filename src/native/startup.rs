use windows::{
    core::HSTRING,
    ApplicationModel::{Activation::ActivationKind, AppInstance, StartupTask, StartupTaskState},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

use super::STARTUP_READY;
use crate::design::{self, Text};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum State {
    Unavailable,
    Off,
    On,
    Managed,
    Checking,
}

impl State {
    pub fn from_message(value: usize) -> Self {
        match value {
            1 => Self::Off,
            2 => Self::On,
            3 => Self::Managed,
            _ => Self::Unavailable,
        }
    }

    pub fn label(self) -> Text {
        match self {
            Self::Unavailable => design::STARTUP_UNAVAILABLE,
            Self::Off => design::STARTUP_OFF,
            Self::On => design::STARTUP_ON,
            Self::Managed => design::STARTUP_MANAGED,
            Self::Checking => design::STARTUP_CHECKING,
        }
    }
}

pub fn activation() -> bool {
    AppInstance::GetActivatedEventArgs()
        .and_then(|args| args.Kind())
        .is_ok_and(|kind| kind == ActivationKind::StartupTask)
}

pub fn request(hwnd: HWND, toggle: bool) -> bool {
    let controller = hwnd.0 as usize;
    std::thread::Builder::new()
        .name("GMsg startup task".into())
        .spawn(move || unsafe {
            let state = if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                let result = task_state(toggle).unwrap_or(State::Unavailable);
                RoUninitialize();
                result
            } else {
                State::Unavailable
            };
            let _ = PostMessageW(
                HWND(controller as *mut _),
                STARTUP_READY,
                WPARAM(state as usize),
                LPARAM(0),
            );
        })
        .is_ok()
}

fn task_state(toggle: bool) -> windows::core::Result<State> {
    let task = StartupTask::GetAsync(&HSTRING::from("GMsgStartup"))?.get()?;
    let mut state = task.State()?;
    if toggle {
        match state {
            StartupTaskState::Enabled => {
                task.Disable()?;
                state = task.State()?;
            }
            StartupTaskState::Disabled => state = task.RequestEnableAsync()?.get()?,
            _ => {}
        }
    }
    Ok(match state {
        StartupTaskState::Disabled => State::Off,
        StartupTaskState::Enabled => State::On,
        _ => State::Managed,
    })
}
