use std::{
    mem::size_of,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    core::{Result, PWSTR, VARIANT},
    Win32::{
        Foundation::{CloseHandle, HWND},
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            SystemInformation::GetSystemWindowsDirectoryW,
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

use super::listener::{compact, Notice, OpenTarget};

const TIMEOUT: Duration = Duration::from_millis(900);

pub(super) fn open(notice: &Notice, job: &mut Option<JoinHandle<()>>) -> bool {
    if job.as_ref().is_some_and(|job| !job.is_finished()) {
        return false;
    }
    let foreground = unsafe { GetForegroundWindow() };
    if !unsafe { shell_host(foreground) || show_notification_center() } {
        return false;
    }
    *job = notice.open_target().and_then(|target| {
        let deadline = Instant::now() + TIMEOUT;
        thread::Builder::new()
            .name("GMsg notification click".into())
            .spawn(move || unsafe {
                if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                    let _ = invoke(&target, deadline);
                    RoUninitialize();
                }
            })
            .ok()
    });
    true
}

unsafe fn invoke(target: &OpenTarget, deadline: Instant) -> Result<()> {
    let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
    automation.SetConnectionTimeout(200)?;
    automation.SetTransactionTimeout(200)?;
    let grid = by_id(&automation, "NotificationCenterGrid")?;
    let list = by_id(&automation, "MainListView")?;
    let (host, list) = loop {
        if Instant::now() >= deadline {
            return Ok(());
        }
        let hwnd = GetForegroundWindow();
        if shell_host(hwnd) {
            if let Ok(list) = automation
                .ElementFromHandle(hwnd)
                .and_then(|root| root.FindFirst(TreeScope_Descendants, &grid))
                .and_then(|pane| pane.FindFirst(TreeScope_Descendants, &list))
            {
                break (hwnd, list);
            }
        }
        thread::sleep(Duration::from_millis(25));
    };

    let Some(input) = last_input() else {
        return Ok(());
    };
    let title = by_id(&automation, "Title")?;
    let content = by_id(&automation, "Content")?;
    let groups = automation.CreatePropertyCondition(
        UIA_ControlTypePropertyId,
        &VARIANT::from(UIA_GroupControlTypeId.0),
    )?;
    let rows = automation.CreatePropertyCondition(
        UIA_ControlTypePropertyId,
        &VARIANT::from(UIA_ListItemControlTypeId.0),
    )?;
    let groups = list.FindAll(TreeScope_Children, &groups)?;
    let mut candidate = None;
    for i in 0..groups.Length()? {
        if Instant::now() >= deadline {
            return Ok(());
        }
        let group = groups.GetElement(i)?;
        if name(&group, TreeScope_Children, &title).as_deref() != Some(&target.app) {
            continue;
        }
        let items = group.FindAll(TreeScope_Children, &rows)?;
        for i in 0..items.Length()? {
            if Instant::now() >= deadline {
                return Ok(());
            }
            let item = items.GetElement(i)?;
            if matches(&item, &title, &content, target) {
                if candidate.is_some() {
                    return Ok(());
                }
                candidate = Some((group.clone(), item));
            }
        }
    }
    let Some((group, item)) = candidate else {
        return Ok(());
    };
    let still_active = || {
        Instant::now() < deadline && GetForegroundWindow() == host && last_input() == Some(input)
    };
    // The accessibility row has no toast ID. Recheck the Windows records before invoking it.
    if still_active()
        && !item.CurrentIsOffscreen()?.as_bool()
        && target.still_unique(deadline)?
        && name(&group, TreeScope_Children, &title).as_deref() == Some(&target.app)
        && matches(&item, &title, &content, target)
    {
        let invoke: IUIAutomationInvokePattern = item.GetCurrentPatternAs(UIA_InvokePatternId)?;
        if still_active() {
            invoke.Invoke()?;
        }
    }
    Ok(())
}

unsafe fn by_id(automation: &IUIAutomation2, id: &str) -> Result<IUIAutomationCondition> {
    automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id))
}

unsafe fn name(
    element: &IUIAutomationElement,
    scope: TreeScope,
    field: &IUIAutomationCondition,
) -> Option<String> {
    let fields = element.FindAll(scope, field).ok()?;
    match fields.Length().ok()? {
        0 => Some(String::new()),
        1 => {
            let name = fields.GetElement(0).ok()?.CurrentName().ok()?;
            Some(compact(name.as_wide(), name.len()))
        }
        _ => None,
    }
}

unsafe fn matches(
    item: &IUIAutomationElement,
    title: &IUIAutomationCondition,
    content: &IUIAutomationCondition,
    target: &OpenTarget,
) -> bool {
    let (Some(mut title), Some(mut body)) = (
        name(item, TreeScope_Descendants, title),
        name(item, TreeScope_Descendants, content),
    ) else {
        return false;
    };
    if body.is_empty() {
        body = std::mem::take(&mut title);
    }
    title == target.title && body == target.body
}

unsafe fn last_input() -> Option<u32> {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };
    GetLastInputInfo(&mut info).as_bool().then_some(info.dwTime)
}

unsafe fn shell_host(hwnd: HWND) -> bool {
    let mut class = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut class) as usize;
    if !matches!(
        String::from_utf16_lossy(&class[..len]).as_str(),
        "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
    ) {
        return false;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return false;
    };
    let mut image = [0u16; 512];
    let mut len = image.len() as u32;
    let path = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(image.as_mut_ptr()),
        &mut len,
    );
    let _ = CloseHandle(process);
    if path.is_err() {
        return false;
    }
    let mut windows = [0u16; 260];
    let size = GetSystemWindowsDirectoryW(Some(&mut windows)) as usize;
    if size == 0 || size >= windows.len() {
        return false;
    }
    let windows = String::from_utf16_lossy(&windows[..size]).to_ascii_lowercase();
    let image = String::from_utf16_lossy(&image[..len as usize]).to_ascii_lowercase();
    matches!(
        image.strip_prefix(&windows),
        Some(
            "\\systemapps\\shellexperiencehost_cw5n1h2txyewy\\shellexperiencehost.exe"
                | "\\system32\\shellhost.exe"
                | "\\explorer.exe"
        )
    )
}

unsafe fn show_notification_center() -> bool {
    let key = |w_vk, dw_flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: w_vk,
                dwFlags: dw_flags,
                ..Default::default()
            },
        },
    };
    let shortcut = [
        key(VK_LWIN, KEYBD_EVENT_FLAGS(0)),
        key(VK_N, KEYBD_EVENT_FLAGS(0)),
        key(VK_N, KEYEVENTF_KEYUP),
        key(VK_LWIN, KEYEVENTF_KEYUP),
    ];
    if [VK_LWIN, VK_RWIN, VK_CONTROL, VK_SHIFT, VK_MENU, VK_N]
        .into_iter()
        .any(|key| GetAsyncKeyState(i32::from(key.0)) < 0)
    {
        return false;
    }
    SendInput(&shortcut, size_of::<INPUT>() as i32) == shortcut.len() as u32
}
