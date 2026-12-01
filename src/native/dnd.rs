use std::{ffi::c_void, mem::size_of, ptr, sync::OnceLock};
use windows::{
    core::{s, w, PCSTR},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

use super::DND_CHANGED;

// WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED reports the active profile, including automatic rules.
// Windows does not expose the standalone toggle through the public FocusSessionManager API.
const ACTIVE_PROFILE: u64 = 0x0d83063e_a3bf1c75;

type Query = unsafe extern "system" fn(
    *const u64,
    *const c_void,
    *const c_void,
    *mut u32,
    *mut u32,
    *mut u32,
) -> i32;
type Callback =
    unsafe extern "system" fn(u64, u32, *const c_void, *mut c_void, *const c_void, u32) -> i32;
type Subscribe = unsafe extern "system" fn(
    *mut *mut c_void,
    u64,
    u32,
    Callback,
    *mut c_void,
    *const c_void,
    u32,
    u32,
) -> i32;
type Unsubscribe = unsafe extern "system" fn(*mut c_void) -> i32;

struct Api {
    query: Query,
    subscription: Option<(Subscribe, Unsubscribe)>,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let module = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let symbol = |name: PCSTR| GetProcAddress(module, name);
        let query = symbol(s!("NtQueryWnfStateData"))?;
        let subscription = symbol(s!("RtlSubscribeWnfStateChangeNotification"))
            .zip(symbol(s!("RtlUnsubscribeWnfStateChangeNotification")))
            .map(|(subscribe, unsubscribe)| {
                (
                    std::mem::transmute::<_, Subscribe>(subscribe),
                    std::mem::transmute::<_, Unsubscribe>(unsubscribe),
                )
            });
        Some(Api {
            query: std::mem::transmute::<_, Query>(query),
            subscription,
        })
    })
    .as_ref()
}

impl Api {
    fn profile(&self) -> Option<(u32, u32)> {
        let (mut stamp, mut profile) = (0, 0);
        let mut size = size_of::<u32>() as u32;
        let status = unsafe {
            (self.query)(
                &ACTIVE_PROFILE,
                ptr::null(),
                ptr::null(),
                &mut stamp,
                &mut profile,
                &mut size,
            )
        };
        (status >= 0 && size == size_of::<u32>() as u32).then_some((stamp, profile))
    }
}

pub(super) fn active() -> bool {
    api()
        .and_then(Api::profile)
        .is_some_and(|(_, profile)| profile != 0)
}

pub(super) struct Watch {
    subscription: *mut c_void,
    unsubscribe: Unsubscribe,
}

impl Watch {
    pub(super) fn new(hwnd: HWND) -> Option<Self> {
        let api = api()?;
        let (subscribe, unsubscribe) = api.subscription?;
        let (stamp, _) = api.profile()?;
        let mut subscription = ptr::null_mut();
        let status = unsafe {
            subscribe(
                &mut subscription,
                ACTIVE_PROFILE,
                stamp,
                changed,
                hwnd.0,
                ptr::null(),
                0,
                0,
            )
        };
        (status >= 0 && !subscription.is_null()).then(|| Self {
            subscription,
            unsubscribe,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        unsafe { (self.unsubscribe)(self.subscription) };
    }
}

unsafe extern "system" fn changed(
    _name: u64,
    _stamp: u32,
    _type: *const c_void,
    context: *mut c_void,
    _buffer: *const c_void,
    _size: u32,
) -> i32 {
    let _ = PostMessageW(HWND(context), DND_CHANGED, WPARAM(0), LPARAM(0));
    0
}
