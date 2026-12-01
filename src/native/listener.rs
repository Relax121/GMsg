use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
use windows::{
    core::{w, Result, HSTRING, PCWSTR, PWSTR},
    Foundation::{
        AsyncOperationCompletedHandler, EventRegistrationToken, IAsyncOperation, TypedEventHandler,
    },
    Win32::{
        Foundation::{ERROR_INSUFFICIENT_BUFFER, HWND, LPARAM, WPARAM},
        Storage::Packaging::Appx::GetCurrentPackageFullName,
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::{
            Shell::*,
            WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL},
        },
    },
    UI::Notifications::{
        KnownNotificationBindings,
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
        UserNotificationChangedEventArgs, UserNotificationChangedKind,
    },
};

use super::{icon::Icon, wide, ACCESS_CHANGED, NEW_NOTICE};
use crate::core::LIMIT;

pub struct Notice {
    pub id: Option<u32>,
    created: Option<i64>,
    pub app_id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub accent: u32,
    pub icon: Icon,
}

impl Notice {
    pub fn sample(index: usize) -> Self {
        let (app, title, body, accent) = [
            (
                "团队协作",
                "林澈 · 产品组",
                "评审稿已更新，下午三点确认交互细节。",
                0x2874b8,
            ),
            ("日历", "日程提醒", "专注时段将在十分钟后开始。", 0x9b4d54),
            (
                "项目消息",
                "周宁 · 设计组",
                "高分屏的样张已经准备好，请查看。",
                0x337c69,
            ),
            (
                "浏览器",
                "构建通知",
                "预览环境已部署，可以开始验收。",
                0x694aa8,
            ),
        ][index % 4];
        Self {
            id: None,
            created: None,
            app_id: String::new(),
            app: app.into(),
            title: title.into(),
            body: body.into(),
            accent,
            icon: Icon::Ready(None),
        }
    }

    pub fn is_duplicate_of(&self, other: &Self) -> bool {
        self.id.is_some()
            && self.id == other.id
            && self.created == other.created
            && self.app_id == other.app_id
            && self.app == other.app
            && self.title == other.title
            && self.body == other.body
    }

    pub fn open(&self) -> bool {
        if self.app_id.is_empty() {
            return false;
        }
        let application = wide(&self.app_id);
        unsafe {
            let manager: Result<IApplicationActivationManager> =
                CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_INPROC_SERVER);
            if manager
                .and_then(|manager| {
                    manager.ActivateApplication(PCWSTR(application.as_ptr()), w!(""), AO_NONE)
                })
                .is_ok()
            {
                return true;
            }
            let shell_path = wide(&format!("shell:AppsFolder\\{}", self.app_id));
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(shell_path.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            )
            .0 as isize
                > 32
        }
    }
}

pub struct Listener {
    api: UserNotificationListener,
    token: Option<EventRegistrationToken>,
    permission: Option<IAsyncOperation<UserNotificationListenerAccessStatus>>,
    inbox: Arc<Mutex<Inbox>>,
}

#[derive(Default)]
struct Inbox {
    paused: bool,
    notices: VecDeque<Notice>,
}

impl Inbox {
    fn push(&mut self, notice: Notice) -> bool {
        if self.paused
            || self
                .notices
                .iter()
                .any(|queued| notice.is_duplicate_of(queued))
        {
            return false;
        }
        let wake = self.notices.is_empty();
        if self.notices.len() == LIMIT {
            self.notices.pop_front();
        }
        self.notices.push_back(notice);
        wake
    }
}

impl Listener {
    pub fn packaged() -> bool {
        let mut size = 0;
        unsafe { GetCurrentPackageFullName(&mut size, PWSTR::null()) == ERROR_INSUFFICIENT_BUFFER }
    }

    pub fn new() -> Result<Self> {
        Ok(Self {
            api: UserNotificationListener::Current()?,
            token: None,
            permission: None,
            inbox: Arc::default(),
        })
    }

    pub fn set_paused(&self, paused: bool) {
        if let Ok(mut inbox) = self.inbox.lock() {
            inbox.paused = paused;
            if paused {
                inbox.notices.clear();
            }
        }
    }

    pub fn take_new(&self) -> [Option<Notice>; LIMIT] {
        match self.inbox.lock() {
            Ok(mut inbox) => std::array::from_fn(|_| inbox.notices.pop_front()),
            Err(_) => [const { None }; LIMIT],
        }
    }

    pub fn attach(&mut self, hwnd: HWND) -> Result<bool> {
        if self.api.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
            if let Some(token) = self.token.take() {
                let _ = self.api.RemoveNotificationChanged(token);
            }
            return Ok(false);
        }
        if self.token.is_none() {
            let hwnd = hwnd.0 as usize;
            let inbox = Arc::clone(&self.inbox);
            let handler = TypedEventHandler::<
                UserNotificationListener,
                UserNotificationChangedEventArgs,
            >::new(move |listener, args| {
                let (Some(listener), Some(args)) = (listener, args) else {
                    return Ok(());
                };
                capture_change(&inbox, hwnd, args.ChangeKind()?, || {
                    if super::dnd::active() {
                        return Ok(None);
                    }
                    Self::read(listener, args.UserNotificationId()?)
                });
                Ok(())
            });
            self.token = Some(self.api.NotificationChanged(&handler)?);
        }
        Ok(true)
    }

    pub fn request(&mut self, hwnd: HWND) -> Result<()> {
        let hwnd = hwnd.0 as usize;
        let operation = self.api.RequestAccessAsync()?;
        operation.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
            unsafe {
                let _ = PostMessageW(HWND(hwnd as *mut _), ACCESS_CHANGED, WPARAM(0), LPARAM(0));
            }
            Ok(())
        }))?;
        self.permission = Some(operation);
        Ok(())
    }

    pub fn permission_result(&mut self) {
        self.permission = None;
    }

    fn read(api: &UserNotificationListener, id: u32) -> Result<Option<Notice>> {
        if api.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
            return Ok(None);
        }
        let notification = api.GetNotification(id)?;
        let created = notification
            .CreationTime()
            .ok()
            .map(|time| time.UniversalTime);
        let info = notification.AppInfo().ok();
        let display = info.as_ref().and_then(|info| info.DisplayInfo().ok());
        let app = display
            .as_ref()
            .and_then(|info| info.DisplayName().ok())
            .map(|name| compact(&name, 48))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Windows 通知".into());
        let app_id = info
            .as_ref()
            .and_then(|info| info.AppUserModelId().ok())
            .map(|id| id.to_string_lossy())
            .unwrap_or_default();
        let payload = notification.Notification()?;
        let binding = payload
            .Visual()?
            .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
        let texts = binding.GetTextElements()?;
        let mut title = String::new();
        let mut body = String::new();
        let mut saw_title = false;
        for text in texts.into_iter().take(8) {
            let text = compact(&text.Text()?, 180);
            if text.is_empty() {
                continue;
            }
            if !saw_title {
                title = text;
                saw_title = true;
            } else {
                if !body.is_empty() {
                    body.push(' ');
                }
                body.push_str(&text);
                if body.len() >= 480 {
                    break;
                }
            }
        }
        if body.is_empty() {
            body = std::mem::take(&mut title);
        }
        if body.is_empty() {
            return Ok(None);
        }
        let accent = [0x2874b8, 0x9b4d54, 0x337c69, 0x694aa8]
            [app_id.bytes().fold(0u8, u8::wrapping_add) as usize % 4];
        let icon = if display.is_some() || !app_id.is_empty() {
            Icon::Pending(display)
        } else {
            Icon::Ready(None)
        };
        Ok(Some(Notice {
            id: Some(id),
            created,
            app_id,
            app,
            title,
            body,
            accent,
            icon,
        }))
    }
}

fn capture_change(
    inbox: &Mutex<Inbox>,
    hwnd: usize,
    kind: UserNotificationChangedKind,
    read: impl FnOnce() -> Result<Option<Notice>>,
) {
    if kind != UserNotificationChangedKind::Added || inbox.lock().map_or(true, |state| state.paused)
    {
        return;
    }
    // A sender can remove or replace its toast before the controller next runs.
    if let Ok(Some(notice)) = read() {
        if let Ok(mut inbox) = inbox.lock() {
            if inbox.push(notice)
                && unsafe { PostMessageW(HWND(hwnd as *mut _), NEW_NOTICE, WPARAM(0), LPARAM(0)) }
                    .is_err()
            {
                inbox.notices.clear();
            }
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some(token) = self.token.take() {
            let _ = self.api.RemoveNotificationChanged(token);
        }
    }
}

fn compact(text: &HSTRING, max: usize) -> String {
    let mut result = String::new();
    let mut space = false;
    for character in char::decode_utf16(text.as_wide().iter().copied()).take(max) {
        let character = character.unwrap_or(char::REPLACEMENT_CHARACTER);
        if character.is_whitespace() || character.is_control() {
            space = !result.is_empty();
        } else {
            if space {
                result.push(' ');
                space = false;
            }
            result.push(character);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_the_system_toast_does_not_remove_its_pending_card() {
        let mut first = Notice::sample(0);
        first.id = Some(1);
        let inbox = Mutex::new(Inbox {
            notices: VecDeque::from([first]),
            paused: false,
        });
        capture_change(&inbox, 0, UserNotificationChangedKind::Removed, || {
            panic!("read removed toast")
        });
        assert_eq!(inbox.lock().unwrap().notices.front().unwrap().id, Some(1));
    }

    #[test]
    fn captures_distinct_messages_on_the_same_id_and_bounds_a_burst() {
        let mut inbox = Inbox::default();
        for index in [0, 0, 1, 2, 3] {
            let mut notice = Notice::sample(index);
            notice.id = Some(1);
            inbox.push(notice);
        }
        let titles: Vec<_> = inbox
            .notices
            .iter()
            .map(|notice| notice.title.as_str())
            .collect();
        assert_eq!(titles, ["日程提醒", "周宁 · 设计组", "构建通知"]);
    }
}
