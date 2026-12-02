use std::{
    mem::size_of,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    core::{w, Result, PWSTR, VARIANT},
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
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

use super::{
    listener::{compact, Notice, OpenTarget, TEXT_LIMIT},
    NOTIFICATION_CENTER_OPENED,
};

const TIMEOUT: Duration = Duration::from_secs(2);
const SHORTCUT_WAIT: Duration = Duration::from_millis(350);

pub(super) fn open(
    notice: &Notice,
    controller: HWND,
    card: HWND,
    job: &mut Option<JoinHandle<()>>,
) {
    if job.as_ref().is_some_and(|job| !job.is_finished()) {
        return;
    }
    let target = notice.open_target();
    let (controller, card) = (controller.0 as usize, card.0 as usize);
    *job = thread::Builder::new()
        .name("GMsg notification click".into())
        .spawn(move || unsafe {
            if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                let _ = navigate(target.as_ref(), HWND(controller as *mut _), card);
                RoUninitialize();
            } else {
                let _ = show_notification_center();
            }
        })
        .ok();
}

unsafe fn navigate(target: Option<&OpenTarget>, controller: HWND, card: usize) -> Result<()> {
    let deadline = Instant::now() + TIMEOUT;
    let automation: IUIAutomation2 =
        match CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) {
            Ok(automation) => automation,
            Err(error) => {
                let _ = show_notification_center();
                return Err(error);
            }
        };
    automation.SetConnectionTimeout(200)?;
    automation.SetTransactionTimeout(200)?;
    let grid = by_id(&automation, "NotificationCenterGrid")?;
    let find = || {
        let hwnd = GetForegroundWindow();
        if !shell_host(hwnd) {
            return None;
        }
        automation
            .ElementFromHandle(hwnd)
            .and_then(|root| root.FindFirst(TreeScope_Descendants, &grid))
            .ok()
            .map(|pane| (hwnd, pane))
    };
    let wait_for_pane = |until: Instant| {
        while Instant::now() < until {
            if let Some(pane) = find() {
                return Some(pane);
            }
            thread::sleep(Duration::from_millis(25));
        }
        None
    };
    let mut pane = find();
    if pane.is_none() && show_notification_center() {
        pane = wait_for_pane(deadline.min(Instant::now() + SHORTCUT_WAIT));
    }
    if pane.is_none() {
        pane = find();
        if pane.is_none() && Instant::now() < deadline {
            open_clock(&automation, || {
                Instant::now() >= deadline || find().is_some()
            })?;
            pane = wait_for_pane(deadline);
        }
    }
    let Some((host, pane)) = pane else {
        return Ok(());
    };
    let _ = PostMessageW(
        controller,
        NOTIFICATION_CENTER_OPENED,
        WPARAM(card),
        LPARAM(0),
    );
    if let Some(target) = target {
        invoke(&automation, &pane, host, target, deadline)?;
    }
    Ok(())
}

unsafe fn open_clock(
    automation: &IUIAutomation2,
    already_open: impl FnOnce() -> bool,
) -> Result<()> {
    let taskbar = FindWindowW(w!("Shell_TrayWnd"), None)?;
    if !system_shell(taskbar) {
        return Ok(());
    }
    let root = automation.ElementFromHandle(taskbar)?;
    let clock = automation.CreatePropertyCondition(
        UIA_ClassNamePropertyId,
        &VARIANT::from("SystemTray.OmniButton"),
    )?;
    let controls = root.FindAll(TreeScope_Descendants, &clock)?;
    if controls.Length()? == 1 {
        let clock = controls.GetElement(0)?;
        if clock.CurrentControlType()? == UIA_ButtonControlTypeId
            && clock.CurrentAutomationId()?.to_string() == "SystemTrayIcon"
            && !clock.CurrentIsOffscreen()?.as_bool()
        {
            let action: IUIAutomationInvokePattern =
                clock.GetCurrentPatternAs(UIA_InvokePatternId)?;
            if !already_open() {
                action.Invoke()?;
            }
        }
    }
    Ok(())
}

unsafe fn invoke(
    automation: &IUIAutomation2,
    pane: &IUIAutomationElement,
    host: HWND,
    target: &OpenTarget,
    deadline: Instant,
) -> Result<()> {
    let list_id = by_id(automation, "MainListView")?;
    let list = loop {
        if Instant::now() >= deadline || GetForegroundWindow() != host {
            return Ok(());
        }
        if let Ok(list) = pane.FindFirst(TreeScope_Descendants, &list_id) {
            break list;
        }
        thread::sleep(Duration::from_millis(25));
    };
    let mut focus = automation.GetFocusedElement()?;
    let title = by_id(automation, "Title")?;
    let content = by_id(automation, "Content")?;
    let groups = automation.CreatePropertyCondition(
        UIA_ControlTypePropertyId,
        &VARIANT::from(UIA_GroupControlTypeId.0),
    )?;
    let rows = automation.CreatePropertyCondition(
        UIA_ControlTypePropertyId,
        &VARIANT::from(UIA_ListItemControlTypeId.0),
    )?;
    let groups = list.FindAll(TreeScope_Children, &groups)?;
    let mut sender = None;
    for i in 0..groups.Length()? {
        if Instant::now() >= deadline {
            return Ok(());
        }
        let group = groups.GetElement(i)?;
        if name(&group, TreeScope_Children, &title).as_deref() == Some(&target.app) {
            if sender.is_some() {
                return Ok(());
            }
            sender = Some(group);
        }
    }
    let Some(group) = sender else {
        return Ok(());
    };
    let still_active = || {
        Instant::now() < deadline
            && GetForegroundWindow() == host
            && [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_ESCAPE]
                .into_iter()
                .all(|key| GetAsyncKeyState(i32::from(key.0)) >= 0)
    };
    let same_focus = |expected: &IUIAutomationElement| {
        automation
            .GetFocusedElement()
            .and_then(|current| automation.CompareElements(expected, &current))
            .is_ok_and(|same| same.as_bool())
    };
    let find_item = || find_row(&group, &rows, &title, &content, target, deadline);
    let mut item = find_item()?;
    if item.is_none() && still_active() {
        if let Ok(expand) = group
            .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
        {
            if expand.CurrentExpandCollapseState()? == ExpandCollapseState_Collapsed
                && target.still_unique(deadline)?
                && same_focus(&focus)
                && still_active()
            {
                expand.Expand()?;
                let until = deadline.min(Instant::now() + Duration::from_millis(650));
                while item.is_none() && still_active() && Instant::now() < until {
                    thread::sleep(Duration::from_millis(25));
                    item = find_item()?;
                }
                focus = automation.GetFocusedElement()?;
            }
        }
    }
    let Some(item) = item else {
        return Ok(());
    };
    // The accessibility row has no toast ID. Recheck the Windows records before invoking it.
    if still_active()
        && !item.CurrentIsOffscreen()?.as_bool()
        && target.still_unique(deadline)?
        && name(&group, TreeScope_Children, &title).as_deref() == Some(&target.app)
        && matches(&item, &title, &content, target)
    {
        let invoke: IUIAutomationInvokePattern = item.GetCurrentPatternAs(UIA_InvokePatternId)?;
        // A pointer move leaves focus alone. Navigation to another control cancels this click.
        if same_focus(&focus) && still_active() {
            invoke.Invoke()?;
        }
    }
    Ok(())
}

unsafe fn find_row(
    group: &IUIAutomationElement,
    rows: &IUIAutomationCondition,
    title: &IUIAutomationCondition,
    content: &IUIAutomationCondition,
    target: &OpenTarget,
    deadline: Instant,
) -> Result<Option<IUIAutomationElement>> {
    let items = group.FindAll(TreeScope_Children, rows)?;
    let mut candidate = None;
    for i in 0..items.Length()? {
        if Instant::now() >= deadline {
            return Ok(None);
        }
        let item = items.GetElement(i)?;
        if matches(&item, title, content, target) {
            if candidate.is_some() {
                return Ok(None);
            }
            candidate = Some(item);
        }
    }
    Ok(candidate)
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
    field_matches(&title, &target.title) && field_matches(&body, &target.body)
}

fn field_matches(actual: &str, captured: &str) -> bool {
    actual == captured || (captured.chars().count() == TEXT_LIMIT && actual.starts_with(captured))
}

#[cfg(test)]
mod tests {
    use super::{field_matches, TEXT_LIMIT};

    #[test]
    fn notification_field_accepts_only_the_rendering_limit_as_a_prefix() {
        let body = "字".repeat(TEXT_LIMIT);
        assert!(field_matches(&format!("{body}尾"), &body));
        assert!(!field_matches("短正文后续", "短正文"));
        assert!(!field_matches(&format!("异{body}"), &body));
    }
}

unsafe fn shell_host(hwnd: HWND) -> bool {
    let mut class = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut class) as usize;
    matches!(
        String::from_utf16_lossy(&class[..len]).as_str(),
        "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
    ) && system_shell(hwnd)
}

unsafe fn system_shell(hwnd: HWND) -> bool {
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
