mod wechat;

use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher as _},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Result, PWSTR},
    Foundation::{
        AsyncOperationCompletedHandler, AsyncStatus, EventRegistrationToken, IAsyncOperation,
        TypedEventHandler,
    },
    Win32::{
        Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HWND, LPARAM, WPARAM},
        Storage::Packaging::Appx::GetCurrentPackageFullName,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW},
    },
    UI::Notifications::{
        KnownNotificationBindings,
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
        NotificationKinds, UserNotification, UserNotificationChangedEventArgs,
        UserNotificationChangedKind,
    },
};

use super::{icon::Icon, ACCESS_CHANGED, NEW_NOTICE};
use crate::core::LIMIT;
use crate::design::{self, Language, Text};
pub(super) use wechat::Watch as WechatWatch;

pub(super) const TEXT_LIMIT: usize = 180;

pub struct Notice {
    pub id: Option<u32>,
    local_wechat: bool,
    sample_index: Option<usize>,
    created: Option<i64>,
    pub app_id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub accent: u32,
    pub icon: Icon,
}

pub(super) struct OpenTarget {
    id: u32,
    created: i64,
    app_id: String,
    pub app: String,
    pub title: String,
    pub body: String,
}

impl OpenTarget {
    pub fn still_unique(&self, deadline: Instant) -> Result<bool> {
        let listener = UserNotificationListener::Current()?;
        if listener.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
            return Ok(false);
        }
        let snapshot = listener.GetNotificationsAsync(NotificationKinds::Toast)?;
        while snapshot.Status()? == AsyncStatus::Started {
            if Instant::now() >= deadline {
                let _ = snapshot.Cancel();
                return Ok(false);
            }
            thread::sleep(Duration::from_millis(15));
        }
        let mut found = false;
        for toast in snapshot.GetResults()? {
            if Instant::now() >= deadline {
                return Ok(false);
            }
            let info = toast.AppInfo()?;
            if compact(info.DisplayInfo()?.DisplayName()?.as_wide(), 48) != self.app {
                continue;
            }
            let Some((title, body)) = content(&toast, false)? else {
                continue;
            };
            if title != self.title || body != self.body {
                continue;
            }
            if found
                || toast.Id()? != self.id
                || toast.CreationTime()?.UniversalTime != self.created
                || info.AppUserModelId()?.to_string_lossy() != self.app_id
            {
                return Ok(false);
            }
            found = true;
        }
        Ok(found)
    }
}

impl Notice {
    pub fn sample(index: usize, language: Language) -> Self {
        let (app, title, body, accent) = [
            (
                Text("团队协作", "Team chat"),
                Text("林澈 · 产品组", "Alex · Product"),
                Text(
                    "评审稿已更新，下午三点确认交互细节。",
                    "The review draft is ready. Let's go over it at 3 p.m.",
                ),
                0x2874b8,
            ),
            (
                Text("日历", "Calendar"),
                Text("日程提醒", "Calendar reminder"),
                Text(
                    "专注时段将在十分钟后开始。",
                    "Your focus session starts in 10 minutes.",
                ),
                0x9b4d54,
            ),
            (
                Text("项目消息", "Project messages"),
                Text("周宁 · 设计组", "Jamie · Design"),
                Text(
                    "高分屏的样张已经准备好，请查看。",
                    "The high-resolution previews are ready to review.",
                ),
                0x337c69,
            ),
            (
                Text("浏览器", "Browser"),
                Text("构建通知", "Build complete"),
                Text(
                    "预览环境已部署，可以开始验收。",
                    "The preview is ready for testing.",
                ),
                0x694aa8,
            ),
        ][index % 4];
        Self {
            id: None,
            local_wechat: false,
            sample_index: Some(index),
            created: None,
            app_id: String::new(),
            app: app.get(language).into(),
            title: title.get(language).into(),
            body: body.get(language).into(),
            accent,
            icon: Icon::Ready(None),
        }
    }

    pub fn localize_sample(&mut self, language: Language) -> bool {
        if self.local_wechat {
            self.app = design::WECHAT_NAME.get(language).into();
            true
        } else if let Some(index) = self.sample_index.filter(|_| self.id.is_none()) {
            *self = Self::sample(index, language);
            true
        } else {
            false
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

    pub(super) fn event_fingerprint(&self) -> Option<u64> {
        let id = self.id?;
        let mut hash = DefaultHasher::new();
        (
            id,
            self.created,
            &self.app_id,
            &self.app,
            &self.title,
            &self.body,
        )
            .hash(&mut hash);
        Some(hash.finish().max(1))
    }

    pub(super) fn matches_wechat_from_other_source(&self, other: &Self) -> bool {
        self.local_wechat != other.local_wechat
            && self.is_wechat()
            && other.is_wechat()
            && self.title == other.title
            && self.body == other.body
    }

    pub(super) fn is_wechat(&self) -> bool {
        self.local_wechat
            || is_wechat_sender(&self.app_id, &self.app)
            || is_forwarded_wechat(&self.app_id, &self.title)
    }

    pub(super) fn is_live(&self) -> bool {
        self.id.is_some() || self.local_wechat
    }

    pub(super) fn rule_sender(&self) -> &str {
        if self.local_wechat {
            "WeChat.exe"
        } else {
            &self.app_id
        }
    }

    pub(super) fn can_group_with(&self, other: &Self) -> bool {
        if self.local_wechat || other.local_wechat {
            return self.local_wechat && other.local_wechat;
        }
        self.id.is_some()
            && other.id.is_some()
            && !self.app_id.is_empty()
            && self.app_id == other.app_id
            && (!is_phone_link_sender(&self.app_id) || self.title == other.title)
    }

    fn local_wechat(title: String, body: String, language: Language) -> Self {
        Self {
            id: None,
            local_wechat: true,
            sample_index: None,
            created: None,
            app_id: String::new(),
            app: design::WECHAT_NAME.get(language).into(),
            title,
            body,
            accent: 0x337c69,
            icon: Icon::Ready(None),
        }
    }

    pub(super) fn open_target(&self) -> Option<OpenTarget> {
        if self.app_id.is_empty() {
            return None;
        }
        Some(OpenTarget {
            id: self.id?,
            created: self.created?,
            app_id: self.app_id.clone(),
            app: self.app.clone(),
            title: self.title.clone(),
            body: self.body.clone(),
        })
    }
}

pub struct Listener {
    api: UserNotificationListener,
    token: Option<EventRegistrationToken>,
    permission: Option<IAsyncOperation<UserNotificationListenerAccessStatus>>,
    inbox: Arc<Mutex<Inbox>>,
}

pub(super) enum Access {
    Connected,
    NeedsConsent,
    Denied,
}

#[derive(Default)]
struct Inbox {
    paused: bool,
    wechat_alerts: bool,
    notices: VecDeque<Notice>,
}

impl Inbox {
    fn set_wechat_alerts(&mut self, enabled: bool) {
        self.wechat_alerts = enabled;
        if !enabled {
            self.notices.retain(|notice| !notice.is_wechat());
        }
    }

    fn push(&mut self, notice: Notice) -> bool {
        if self.paused
            || (!self.wechat_alerts && notice.is_wechat())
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

    pub fn new(wechat_alerts: bool) -> Result<Self> {
        Ok(Self {
            api: UserNotificationListener::Current()?,
            token: None,
            permission: None,
            inbox: Arc::new(Mutex::new(Inbox {
                wechat_alerts,
                ..Inbox::default()
            })),
        })
    }

    pub fn set_wechat_alerts(&self, enabled: bool) {
        if let Ok(mut inbox) = self.inbox.lock() {
            inbox.set_wechat_alerts(enabled);
        }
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

    pub fn attach(&mut self, hwnd: HWND) -> Result<Access> {
        let status = self.api.GetAccessStatus()?;
        if status != UserNotificationListenerAccessStatus::Allowed {
            if let Some(token) = self.token.take() {
                let _ = self.api.RemoveNotificationChanged(token);
            }
            return Ok(if status == UserNotificationListenerAccessStatus::Denied {
                Access::Denied
            } else {
                Access::NeedsConsent
            });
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
                capture_change(&inbox, hwnd, args.ChangeKind()?, |wechat_alerts| {
                    if super::dnd::active() {
                        return Ok(None);
                    }
                    Self::read(listener, args.UserNotificationId()?, wechat_alerts)
                });
                Ok(())
            });
            self.token = Some(self.api.NotificationChanged(&handler)?);
        }
        Ok(Access::Connected)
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

    fn read(
        api: &UserNotificationListener,
        id: u32,
        wechat_alerts: bool,
    ) -> Result<Option<Notice>> {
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
            .map(|name| compact(name.as_wide(), 48))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Windows".into());
        let app_id = info
            .as_ref()
            .and_then(|info| info.AppUserModelId().ok())
            .map(|id| id.to_string_lossy())
            .unwrap_or_default();
        if !wechat_alerts && is_wechat_sender(&app_id, &app) {
            return Ok(None);
        }
        let exclude_wechat = !wechat_alerts && is_phone_link_sender(&app_id);
        let Some((title, body)) = content(&notification, exclude_wechat)? else {
            return Ok(None);
        };
        let accent = [0x2874b8, 0x9b4d54, 0x337c69, 0x694aa8]
            [app_id.bytes().fold(0u8, u8::wrapping_add) as usize % 4];
        let icon = if display.is_some() || !app_id.is_empty() {
            Icon::Pending(display)
        } else {
            Icon::Ready(None)
        };
        Ok(Some(Notice {
            id: Some(id),
            local_wechat: false,
            sample_index: None,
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

pub(super) fn window_image(hwnd: HWND) -> Option<String> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut image = [0u16; 512];
        let mut len = image.len() as u32;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(image.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&image[..len as usize]))
    }
}

fn is_wechat_executable(name: &str) -> bool {
    name.eq_ignore_ascii_case("Weixin.exe") || name.eq_ignore_ascii_case("WeChat.exe")
}

fn is_wechat_sender(app_id: &str, app: &str) -> bool {
    let sender = app_id.rsplit(['\\', '/']).next().unwrap_or(app_id);
    let package = sender.split(['_', '!']).next().unwrap_or(sender);
    is_wechat_name(app)
        || is_wechat_executable(sender)
        || ["WeChat", "Weixin", "Tencent.WeChat", "Tencent.Weixin"]
            .iter()
            .any(|name| sender.eq_ignore_ascii_case(name))
        || package.eq_ignore_ascii_case("TencentWeChatLimited.WeChatforWindows")
}

fn is_wechat_name(name: &str) -> bool {
    ["微信", "WeChat", "Weixin"]
        .iter()
        .any(|label| name.eq_ignore_ascii_case(label))
}

fn is_forwarded_wechat(app_id: &str, title: &str) -> bool {
    // Phone Link uses the mobile app's name as the first text line.
    is_phone_link_sender(app_id) && is_wechat_name(title)
}

fn is_phone_link_sender(app_id: &str) -> bool {
    app_id
        .split('!')
        .next()
        .is_some_and(|package| package.eq_ignore_ascii_case("Microsoft.YourPhone_8wekyb3d8bbwe"))
}

fn content(
    notification: &UserNotification,
    exclude_forwarded_wechat: bool,
) -> Result<Option<(String, String)>> {
    let payload = notification.Notification()?;
    let binding = payload
        .Visual()?
        .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let texts = binding.GetTextElements()?;
    let mut title = String::new();
    let mut body = String::new();
    for text in texts.into_iter().take(8) {
        let text = compact(text.Text()?.as_wide(), TEXT_LIMIT);
        if text.is_empty() {
            continue;
        }
        if title.is_empty() {
            if exclude_forwarded_wechat && is_wechat_name(&text) {
                return Ok(None);
            }
            title = text;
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
    Ok((!body.is_empty()).then_some((title, body)))
}

fn capture_change(
    inbox: &Mutex<Inbox>,
    hwnd: usize,
    kind: UserNotificationChangedKind,
    read: impl FnOnce(bool) -> Result<Option<Notice>>,
) {
    if kind != UserNotificationChangedKind::Added {
        return;
    }
    let wechat_alerts = match inbox.lock() {
        Ok(state) if !state.paused => state.wechat_alerts,
        _ => return,
    };
    // A sender can remove or replace its toast before the controller next runs.
    if let Ok(Some(notice)) = read(wechat_alerts) {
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

pub(super) fn compact(text: &[u16], max: usize) -> String {
    let mut result = String::new();
    let mut space = false;
    for character in char::decode_utf16(text.iter().copied()).take(max) {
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
    fn grouping_uses_a_real_sender_and_keeps_forwarded_mobile_apps_separate() {
        let sample = Notice::sample(0, Language::English);
        let mut first = Notice::sample(0, Language::English);
        first.id = Some(1);
        first.app_id = "Microsoft.YourPhone_8wekyb3d8bbwe!App".into();
        first.title = "App A".into();
        let mut second = Notice::sample(1, Language::English);
        second.id = Some(2);
        second.app_id.clone_from(&first.app_id);
        second.title = "App B".into();
        assert!(!first.can_group_with(&sample));
        assert!(!first.can_group_with(&second));
        second.title.clone_from(&first.title);
        assert!(first.can_group_with(&second));
    }

    #[test]
    fn changing_language_updates_samples_and_preserves_original_notification_text() {
        let mut sample = Notice::sample(1, Language::Chinese);
        assert!(sample.localize_sample(Language::English));
        assert_eq!(sample.title, "Calendar reminder");
        assert!(sample.localize_sample(Language::Chinese));
        assert_eq!(sample.title, "日程提醒");

        let mut original = Notice::sample(0, Language::Chinese);
        original.id = Some(1);
        original.title = "原始标题".into();
        original.body = "原始正文".into();
        assert!(!original.localize_sample(Language::English));
        assert_eq!(original.title, "原始标题");
        assert_eq!(original.body, "原始正文");
    }

    #[test]
    fn removing_the_system_toast_does_not_remove_its_pending_card() {
        let mut first = Notice::sample(0, Language::Chinese);
        first.id = Some(1);
        let inbox = Mutex::new(Inbox {
            notices: VecDeque::from([first]),
            ..Inbox::default()
        });
        capture_change(&inbox, 0, UserNotificationChangedKind::Removed, |_| {
            panic!("read removed toast")
        });
        assert_eq!(inbox.lock().unwrap().notices.front().unwrap().id, Some(1));
    }

    #[test]
    fn wechat_is_opt_in_and_switching_off_clears_only_wechat_alerts() {
        assert!(is_wechat_sender(r"C:\\Apps\\Weixin.exe", "Windows"));
        assert!(is_wechat_sender("Tencent.WeChat", "Windows"));
        assert!(is_wechat_sender("", "微信"));
        assert!(!is_wechat_sender("Tencent.WeCom", "企业微信"));
        assert!(!is_wechat_sender("", "WeChat Work"));
        let phone_link = "Microsoft.YourPhone_8wekyb3d8bbwe!App";
        assert!(is_forwarded_wechat(phone_link, "WeChat"));
        assert!(!is_forwarded_wechat(phone_link, "企业微信"));
        assert!(!is_forwarded_wechat("OtherApp", "微信"));

        let make_wechat = || {
            let mut notice = Notice::sample(0, Language::Chinese);
            notice.id = Some(1);
            notice.app = "微信".to_owned();
            notice
        };
        let mut inbox = Inbox::default();
        assert!(!inbox.push(make_wechat()));
        assert!(inbox.notices.is_empty());
        inbox.set_wechat_alerts(true);
        assert!(inbox.push(make_wechat()));
        let mut forwarded = Notice::sample(0, Language::Chinese);
        forwarded.app_id = phone_link.to_owned();
        forwarded.title = "微信".into();
        inbox.push(forwarded);
        assert_eq!(inbox.notices.len(), 2);
        inbox.push(Notice::sample(1, Language::Chinese));
        inbox.set_wechat_alerts(false);
        inbox.push(make_wechat());
        assert_eq!(inbox.notices.len(), 1);
        assert_eq!(inbox.notices[0].app, "日历");
    }

    #[test]
    fn captures_distinct_messages_on_the_same_id_and_bounds_a_burst() {
        let mut inbox = Inbox::default();
        for index in [0, 0, 1, 2, 3] {
            let mut notice = Notice::sample(index, Language::Chinese);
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
