//! Resolve a Windows sender by its application identity, never by a display
//! name alone. No launch arguments, commands or links are taken from the toast.
use super::{window_image, OpenTarget};
use std::{
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Result, BSTR, HSTRING, PCWSTR, PWSTR, VARIANT},
    ApplicationModel::AppInfo,
    Win32::{
        Foundation::{CloseHandle, BOOL, ERROR_SUCCESS, HWND, LPARAM},
        Storage::{
            EnhancedStorage::PKEY_AppUserModel_ID, Packaging::Appx::GetApplicationUserModelId,
        },
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER},
            Threading::{GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
        UI::{
            Accessibility::*,
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON},
            Shell::{
                ApplicationActivationManager, IApplicationActivationManager,
                PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
                AO_NONE,
            },
            WindowsAndMessaging::*,
        },
    },
};

unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool()
        || GetWindow(hwnd, GW_OWNER).is_ok()
        || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
    {
        return BOOL(1);
    }
    let windows = &mut *(param.0 as *mut Vec<HWND>);
    windows.push(hwnd);
    BOOL::from(windows.len() < 128)
}

unsafe fn sender(hwnd: HWND, id: &str) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == GetCurrentProcessId() {
        return false;
    }
    if std::path::Path::new(id).is_absolute() {
        return window_image(hwnd).is_some_and(|exe| exe.eq_ignore_ascii_case(id));
    }
    // Per-window IDs take precedence for multi-profile and hosted applications.
    if let Ok(store) = SHGetPropertyStoreForWindow::<_, IPropertyStore>(hwnd) {
        if let Ok(value) = store.GetValue(&PKEY_AppUserModel_ID) {
            if let Ok(explicit) = BSTR::try_from(&value) {
                if !explicit.is_empty() {
                    return explicit.to_string().eq_ignore_ascii_case(id);
                }
            }
        }
    }
    if !id.contains('!') {
        return false;
    }
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return false;
    };
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    let status = GetApplicationUserModelId(process, &mut len, PWSTR(buf.as_mut_ptr()));
    let _ = CloseHandle(process);
    status == ERROR_SUCCESS
        && len > 1
        && len as usize <= buf.len()
        && String::from_utf16_lossy(&buf[..len as usize - 1]).eq_ignore_ascii_case(id)
}

unsafe fn title_matches(hwnd: HWND, title: &str) -> bool {
    if title.is_empty() {
        return false;
    }
    let mut buf = [0u16; 512];
    let len = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
    len < buf.len() - 1 && String::from_utf16_lossy(&buf[..len]).trim() == title
}

// None permits notification-center fallback. Some(false) means the user
// reached the app only: retain the original notification for an explicit retry.
pub(super) unsafe fn open(
    id: &str,
    target: Option<&OpenTarget>,
    current: &impl Fn() -> bool,
) -> Option<bool> {
    if id.is_empty() || !current() {
        return None;
    }
    let deadline = Instant::now() + Duration::from_millis(650);
    let mut windows = Vec::<HWND>::new();
    let _ = EnumWindows(
        Some(collect),
        LPARAM((&mut windows as *mut Vec<HWND>) as isize),
    );
    if windows.len() >= 128 {
        return None;
    }
    let title = target
        .filter(|t| t.title != t.app && t.title.chars().count() < super::TEXT_LIMIT)
        .map_or("", |t| t.title.trim());
    let mut exact = None;
    let mut matched = Vec::new();
    for hwnd in windows {
        if !current() || Instant::now() >= deadline {
            return None;
        }
        if !sender(hwnd, id) {
            continue;
        }
        if title_matches(hwnd, title) && exact.replace(hwnd).is_some() {
            return None;
        }
        matched.push(hwnd);
    }
    if matched.is_empty() {
        // Only a registered, packaged application can be started. No arbitrary
        // executable path is ever passed to the shell.
        let (family, _) = id.split_once('!')?;
        let name = HSTRING::from(id);
        let info = AppInfo::GetFromAppUserModelId(&name).ok()?;
        if family.is_empty()
            || !info
                .PackageFamilyName()
                .ok()?
                .to_string_lossy()
                .eq_ignore_ascii_case(family)
            || info.AppUserModelId().ok()? != name
        {
            return None;
        }
        let manager: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER).ok()?;
        if !current() {
            return Some(false);
        }
        manager
            .ActivateApplication(PCWSTR(name.as_ptr()), PCWSTR::null(), AO_NONE)
            .ok()?;
        return Some(false);
    }
    let hwnd = match (exact, matched.as_slice()) {
        (Some(hwnd), _) => hwnd,
        (None, [hwnd]) => *hwnd,
        _ => return None,
    };
    if !current() || !sender(hwnd, id) {
        return None;
    }
    let until = Instant::now() + Duration::from_millis(600);
    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        while IsIconic(hwnd).as_bool() {
            if !current() || Instant::now() >= until {
                return Some(false);
            }
            thread::sleep(Duration::from_millis(30));
        }
    }
    if !current() || !IsWindowVisible(hwnd).as_bool() {
        return Some(false);
    }
    if GetForegroundWindow() != hwnd {
        let _ = SetForegroundWindow(hwnd);
    }
    while GetForegroundWindow() != hwnd {
        if !current() || Instant::now() >= until {
            return Some(false);
        }
        thread::sleep(Duration::from_millis(30));
    }
    if !current() || !sender(hwnd, id) {
        return Some(false);
    }
    if exact.is_some() && title_matches(hwnd, title) {
        return Some(true);
    }
    if title.is_empty() {
        return Some(false);
    }
    let chat = window_image(hwnd).is_some_and(|path| {
        let exe = path.rsplit('\\').next().unwrap_or_default();
        [
            "QQ.exe",
            "TIM.exe",
            "DingTalk.exe",
            "Feishu.exe",
            "Lark.exe",
            "Telegram.exe",
            "ms-teams.exe",
        ]
        .iter()
        .any(|name| exe.eq_ignore_ascii_case(name))
    });
    if !chat {
        return Some(false);
    }
    let deadline = Instant::now() + Duration::from_millis(850);
    Some(
        select_chat(hwnd, title, || {
            current()
                && Instant::now() < deadline
                && GetForegroundWindow() == hwnd
                && [VK_LBUTTON, VK_RBUTTON, VK_ESCAPE]
                    .into_iter()
                    .all(|key| GetAsyncKeyState(i32::from(key.0)) >= 0)
                && sender(hwnd, id)
        })
        .unwrap_or(false),
    )
}

// Only select an unambiguous chat in a recognized list. Never invoke a
// similarly named button, search the user's chats or synthesize text input.
unsafe fn select_chat(hwnd: HWND, title: &str, active: impl Fn() -> bool) -> Result<bool> {
    let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
    automation.SetConnectionTimeout(180)?;
    automation.SetTransactionTimeout(180)?;
    let root = automation.ElementFromHandle(hwnd)?;
    let kind = |v: UIA_CONTROLTYPE_ID| {
        automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(v.0))
    };
    let cache = automation.CreateCacheRequest()?;
    cache.SetTreeScope(TreeScope_Element)?;
    cache.AddProperty(UIA_NamePropertyId)?;
    let lists =
        root.FindAllBuildCache(TreeScope_Descendants, &kind(UIA_ListControlTypeId)?, &cache)?;
    let mut list = None;
    if lists.Length()? > 32 {
        return Ok(false);
    }
    for i in 0..lists.Length()? {
        let el = lists.GetElement(i)?;
        if matches!(
            el.CachedName()?.to_string().trim(),
            "会话"
                | "会话列表"
                | "聊天"
                | "聊天列表"
                | "最近会话"
                | "Chats"
                | "Conversations"
                | "Chat list"
                | "Recent chats"
        ) {
            if list.replace(el).is_some() {
                return Ok(false);
            }
        }
    }
    let Some(list) = list else {
        return Ok(false);
    };
    if !active() {
        return Ok(false);
    }
    let rows = automation.CreateOrCondition(
        &kind(UIA_ListItemControlTypeId)?,
        &kind(UIA_DataItemControlTypeId)?,
    )?;
    let items = list.FindAllBuildCache(TreeScope_Children, &rows, &cache)?;
    if items.Length()? > 256 {
        return Ok(false);
    }
    let matches_title = |name: &str| name.lines().next().is_some_and(|s| s.trim() == title);
    let mut row = None;
    for i in 0..items.Length()? {
        let el = items.GetElement(i)?;
        if matches_title(&el.CachedName()?.to_string()) && row.replace(el).is_some() {
            return Ok(false);
        }
    }
    let Some(row) = row else {
        return Ok(false);
    };
    let pattern: IUIAutomationSelectionItemPattern =
        row.GetCurrentPatternAs(UIA_SelectionItemPatternId)?;
    if !matches_title(&row.CurrentName()?.to_string()) || !active() {
        return Ok(false);
    }
    if !pattern.CurrentIsSelected()?.as_bool() {
        pattern.Select()?;
    }
    Ok(pattern.CurrentIsSelected()?.as_bool()
        && matches_title(&row.CurrentName()?.to_string())
        && active())
}
