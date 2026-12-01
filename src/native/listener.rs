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

use super::{wide, ACCESS_CHANGED, NEW_NOTICE};

pub struct Notice {
    pub id: Option<u32>,
    pub app_id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub accent: u32,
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
            app_id: String::new(),
            app: app.into(),
            title: title.into(),
            body: body.into(),
            accent,
        }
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
        })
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
            let handler = TypedEventHandler::<
                UserNotificationListener,
                UserNotificationChangedEventArgs,
            >::new(move |_, args| {
                if let Some(args) = args {
                    let added = args.ChangeKind()? == UserNotificationChangedKind::Added;
                    let hwnd = HWND(hwnd as *mut _);
                    unsafe {
                        let _ = PostMessageW(
                            hwnd,
                            NEW_NOTICE,
                            WPARAM(args.UserNotificationId()? as usize),
                            LPARAM(isize::from(added)),
                        );
                    }
                }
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

    pub fn read(&self, id: u32) -> Result<Option<Notice>> {
        if self.api.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
            return Ok(None);
        }
        let notification = self.api.GetNotification(id)?;
        let info = notification.AppInfo().ok();
        let app = info
            .as_ref()
            .and_then(|info| info.DisplayInfo().ok())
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
        Ok(Some(Notice {
            id: Some(id),
            app_id,
            app,
            title,
            body,
            accent,
        }))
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
