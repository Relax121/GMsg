use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Result, VARIANT},
    Win32::{
        Foundation::{BOOL, HWND, LPARAM, WPARAM},
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            SystemInformation::GetLocalTime,
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
};

use super::{compact, is_wechat_executable, window_image, Notice, TEXT_LIMIT};
use crate::{core::LIMIT, design::Language, native::NEW_WECHAT_NOTICE};

const POLL: Duration = Duration::from_millis(1500);
const IDLE: Duration = Duration::from_secs(4);
const MAX_ROWS: i32 = 64;
const MAX_LIST_CANDIDATES: i32 = 48;

pub(in crate::native) struct Watch {
    _stop: Sender<()>,
    pending: Receiver<Vec<Message>>,
    ready: Arc<AtomicBool>,
}

impl Watch {
    pub(in crate::native) fn start(controller: HWND) -> Option<Self> {
        let (stop, stopped) = mpsc::channel();
        let (output, pending) = mpsc::sync_channel(1);
        let controller = controller.0 as usize;
        let ready = Arc::new(AtomicBool::new(false));
        let worker_ready = Arc::clone(&ready);
        thread::Builder::new()
            .name("GMsg WeChat".into())
            .spawn(move || unsafe {
                if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                    let _ = scan(HWND(controller as *mut _), &stopped, &output, &worker_ready);
                    RoUninitialize();
                }
            })
            .ok()?;
        Some(Self {
            _stop: stop,
            pending,
            ready,
        })
    }

    pub(in crate::native) fn preview_ready(&self) -> bool {
        self.ready.load(Ordering::Relaxed)
    }

    pub(in crate::native) fn take(&self, language: Language) -> Vec<Notice> {
        self.pending
            .try_iter()
            .flatten()
            .map(|message| Notice::local_wechat(message.sender, message.body, language))
            .collect()
    }
}

unsafe fn scan(
    controller: HWND,
    stop: &Receiver<()>,
    output: &mpsc::SyncSender<Vec<Message>>,
    ready: &AtomicBool,
) -> Result<()> {
    let reader = Reader::new()?;
    let mut tracked = Tracker::default();
    loop {
        let rows = if crate::native::dnd::active() {
            tracked = Tracker::default();
            None
        } else {
            reader.read()
        };
        if stop.try_recv() != Err(TryRecvError::Empty) {
            return Ok(());
        }
        let available = rows.is_some();
        let changed = ready.swap(available, Ordering::Relaxed) != available;
        let queued = rows.is_some_and(|(hwnd, rows)| {
            let messages = tracked.update(hwnd.0 as usize, rows);
            !messages.is_empty() && output.try_send(messages).is_ok()
        });
        if queued || changed {
            let _ = PostMessageW(controller, NEW_WECHAT_NOTICE, WPARAM(0), LPARAM(0));
        }
        let interval = if available { POLL } else { IDLE };
        if !matches!(
            stop.recv_timeout(interval),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            return Ok(());
        }
    }
}

struct Reader {
    automation: IUIAutomation2,
    cell: IUIAutomationCondition,
    list: IUIAutomationCondition,
    list_candidates: IUIAutomationCondition,
    list_cache: IUIAutomationCacheRequest,
    item: IUIAutomationCondition,
    cache: IUIAutomationCacheRequest,
}

impl Reader {
    unsafe fn new() -> Result<Self> {
        let automation: IUIAutomation2 =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        automation.SetConnectionTimeout(250)?;
        automation.SetTransactionTimeout(250)?;
        let class = |name| {
            automation.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(name))
        };
        let cell = automation.CreateOrCondition(
            &class("mmui::ChatSessionCell")?,
            &class("mmui::SessionCell")?,
        )?;
        let list = automation
            .CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("session_list"))?;
        let list_candidates = automation.CreateOrCondition(
            &automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ListControlTypeId.0),
            )?,
            &class("mmui::SessionListView")?,
        )?;
        let list_cache = automation.CreateCacheRequest()?;
        list_cache.SetTreeScope(TreeScope_Element)?;
        list_cache.AddProperty(UIA_AutomationIdPropertyId)?;
        let item = automation.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_ListItemControlTypeId.0),
        )?;
        let cache = automation.CreateCacheRequest()?;
        cache.SetTreeScope(TreeScope_Element)?;
        cache.SetAutomationElementMode(AutomationElementMode_None)?;
        cache.AddProperty(UIA_NamePropertyId)?;
        cache.AddProperty(UIA_AutomationIdPropertyId)?;
        Ok(Self {
            automation,
            cell,
            list,
            list_candidates,
            list_cache,
            item,
            cache,
        })
    }

    unsafe fn read(&self) -> Option<(HWND, Vec<Session>)> {
        let mut windows = Vec::<HWND>::new();
        let _ = EnumWindows(
            Some(wechat_window),
            LPARAM((&mut windows as *mut Vec<HWND>) as isize),
        );
        let mut empty_list = None;
        for hwnd in windows {
            if let Ok(Some(rows)) = self.read_window(hwnd) {
                if !rows.is_empty() {
                    return Some((hwnd, rows));
                }
                empty_list.get_or_insert(hwnd);
            }
        }
        empty_list.map(|hwnd| (hwnd, Vec::new()))
    }

    unsafe fn read_window(&self, hwnd: HWND) -> Result<Option<Vec<Session>>> {
        let root = self.automation.ElementFromHandle(hwnd)?;
        let cells = root.FindAllBuildCache(TreeScope_Descendants, &self.cell, &self.cache)?;
        let cells = if cells.Length()? == 0 {
            let list = if let Ok(list) = root.FindFirst(TreeScope_Descendants, &self.list) {
                list
            } else {
                // Newer clients can qualify the same AutomationId with its parent path.
                let candidates = root.FindAllBuildCache(
                    TreeScope_Descendants,
                    &self.list_candidates,
                    &self.list_cache,
                )?;
                let list = (0..candidates.Length()?.min(MAX_LIST_CANDIDATES)).find_map(|index| {
                    let element = candidates.GetElement(index).ok()?;
                    let id = element.CachedAutomationId().ok()?;
                    let id = String::from_utf16_lossy(id.as_wide());
                    (id.rsplit('.').next() == Some("session_list")).then_some(element)
                });
                let Some(list) = list else {
                    return Ok(None);
                };
                list
            };
            list.FindAllBuildCache(TreeScope_Children, &self.item, &self.cache)?
        } else {
            cells
        };
        let count = cells.Length()?;
        let time = GetLocalTime();
        let minute = time.wHour * 60 + time.wMinute;
        let rows: Vec<_> = (0..count.min(MAX_ROWS))
            .filter_map(|index| {
                let element = cells.GetElement(index).ok()?;
                let name = String::from_utf16_lossy(element.CachedName().ok()?.as_wide());
                let id = String::from_utf16_lossy(element.CachedAutomationId().ok()?.as_wide());
                Session::parse(&name, &id, minute)
            })
            .collect();
        Ok((count == 0 || !rows.is_empty()).then_some(rows))
    }
}

unsafe extern "system" fn wechat_window(hwnd: HWND, context: LPARAM) -> BOOL {
    let mut class = [0; 64];
    let count = GetClassNameW(hwnd, &mut class).max(0) as usize;
    let name = String::from_utf16_lossy(&class[..count]);
    if (name == "mmui::MainWindow" || (name.starts_with("Qt") && name.ends_with("QWindowIcon")))
        && window_image(hwnd)
            .is_some_and(|path| path.rsplit('\\').next().is_some_and(is_wechat_executable))
    {
        let windows = &mut *(context.0 as *mut Vec<HWND>);
        windows.push(hwnd);
        return BOOL::from(windows.len() < 4);
    }
    BOOL(1)
}

#[derive(Hash)]
struct Message {
    sender: String,
    body: String,
}

struct Session {
    key: u64,
    unread: u32,
    recent: bool,
    message: Option<Message>,
}

impl Session {
    fn parse(name: &str, id: &str, minute: u16) -> Option<Self> {
        let mut lines = name
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(32);
        let contact = lines.next()?;
        let mut unread = 0;
        let mut group = id.contains("@chatroom") || contact.ends_with('群');
        let mut hidden_preview = false;
        let mut timestamp = "";
        let mut summary = Vec::new();
        for line in lines {
            if let Some(count) = unread_count(line) {
                unread = count;
                continue;
            }
            match line {
                "消息免打扰" | "免打扰" | "静音" | "Muted" => hidden_preview = true,
                "群聊" | "Group chat" | "Group Chat" => group = true,
                "已置顶" | "置顶聊天" | "有人@我" | "@我" | "Pinned" => {}
                _ if clock(line).is_some()
                    || line == "刚刚"
                    || line == "Just now"
                    || line == "昨天"
                    || line == "前天" =>
                {
                    timestamp = line
                }
                _ if timestamp.is_empty() => summary.push(line),
                _ => {}
            }
        }
        let summary = summary.join(" ");
        let message = if hidden_preview || unread == 0 {
            None
        } else {
            message(contact, &summary, group)
        };
        let key = fingerprint(if id.is_empty() { contact } else { id });
        let recent = timestamp == "刚刚"
            || timestamp == "Just now"
            || clock(timestamp).is_some_and(|then| (minute + 1440 - then) % 1440 <= 1);
        Some(Self {
            key,
            unread,
            recent,
            message,
        })
    }
}

fn message(contact: &str, summary: &str, group: bool) -> Option<Message> {
    let summary = summary.trim();
    let split = summary
        .split_once([':', '：'])
        .map(|(sender, body)| (sender.trim(), body.trim()));
    if split.is_some_and(|(sender, _)| sender == "我" || sender.eq_ignore_ascii_case("You")) {
        return None;
    }
    let (sender, body) = if group { split? } else { (contact, summary) };
    if sender.is_empty()
        || body.is_empty()
        || matches!(
            body,
            "收到一条新消息"
                | "收到新消息"
                | "You have a new message"
                | "[图片]"
                | "[语音]"
                | "[视频]"
                | "[动画表情]"
                | "[表情]"
                | "[Image]"
                | "[Voice]"
                | "[Video]"
        )
    {
        return None;
    }
    let fit = |text: &str, limit| {
        let mut result = compact(
            &text.encode_utf16().take(limit * 2).collect::<Vec<_>>(),
            limit,
        );
        if text.chars().count() > limit {
            result.push('…');
        }
        result
    };
    Some(Message {
        sender: fit(sender, 48),
        body: fit(body, TEXT_LIMIT),
    })
}

fn unread_count(line: &str) -> Option<u32> {
    if let Some(count) = line
        .strip_prefix('[')
        .and_then(|line| line.strip_suffix(']'))
    {
        return count.trim_end_matches('条').trim().parse().ok();
    }
    [
        "条未读消息",
        "条未读",
        "条新消息",
        " unread messages",
        " unread message",
    ]
    .into_iter()
    .find_map(|suffix| line.strip_suffix(suffix)?.trim().parse().ok())
}

fn clock(line: &str) -> Option<u16> {
    let (hour, minute) = line.split_once(':')?;
    if hour.len() > 2 || minute.len() != 2 {
        return None;
    }
    let (hour, minute): (u16, u16) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

fn fingerprint(value: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[derive(Default)]
struct Tracker {
    window: Option<usize>,
    empty_snapshot: bool,
    // Only the unread count and fingerprint survive a poll.
    seen: HashMap<u64, (u32, Option<u64>, Instant)>,
}

impl Tracker {
    fn update(&mut self, window: usize, rows: Vec<Session>) -> Vec<Message> {
        let comparing = self.window.replace(window) == Some(window);
        let was_empty = std::mem::replace(&mut self.empty_snapshot, rows.is_empty());
        if !comparing {
            self.seen.clear();
        }
        let now = Instant::now();
        self.seen
            .retain(|_, (_, _, seen)| now.duration_since(*seen) < Duration::from_secs(120));
        let mut batch = Vec::with_capacity(LIMIT);
        for session in rows {
            let signature = session.message.as_ref().map(fingerprint);
            let old = self
                .seen
                .insert(session.key, (session.unread, signature, now));
            let changed = old.map_or(was_empty || session.recent, |(unread, previous, _)| {
                session.unread > unread
                    || (session.unread == unread && previous.is_some() && previous != signature)
            });
            if comparing && changed && batch.len() < LIMIT {
                batch.extend(session.message);
            }
        }
        batch.reverse();
        batch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_contact_and_text_and_preserves_colons_in_direct_messages() {
        let session = Session::parse(
            "小林\n已置顶\n[2条]\n会议：周五上午十点\n10:01",
            "session_item_lin",
            601,
        )
        .unwrap();
        assert_eq!(session.unread, 2);
        assert!(session.recent);
        let message = session.message.unwrap();
        assert_eq!(message.sender, "小林");
        assert_eq!(message.body, "会议：周五上午十点");
    }

    #[test]
    fn extracts_the_group_sender_and_skips_incomplete_previews() {
        let group = "session_item_team@chatroom";
        let session =
            Session::parse("设计\n[1条]\n小林: 新版草图已完成。\n23:59", group, 0).unwrap();
        let message = session.message.unwrap();
        assert_eq!(message.sender, "小林");
        assert_eq!(message.body, "新版草图已完成。");
        for preview in ["未标明是谁", "小林: [图片]", "小林: ", "我: 自己发的"] {
            let raw = format!("设计\n[1条]\n{preview}\n12:00");
            assert!(Session::parse(&raw, group, 720).unwrap().message.is_none());
        }
    }

    #[test]
    fn ignores_the_initial_snapshot_and_repeated_reads() {
        let mut tracker = Tracker::default();
        let row = |count, text| {
            let raw = format!("小林\n[{count}条]\n{text}\n10:01");
            vec![Session::parse(&raw, "session_item_lin", 601).unwrap()]
        };
        assert!(tracker.update(1, row(1, "已有未读")).is_empty());
        assert_eq!(tracker.update(1, row(2, "新的草图已发出")).len(), 1);
        assert!(tracker.update(1, row(2, "新的草图已发出")).is_empty());
        assert!(tracker.update(1, row(1, "新的草图已发出")).is_empty());
        assert!(tracker.update(2, row(2, "另一个窗口的旧消息")).is_empty());
    }

    #[test]
    fn detects_the_first_unread_after_an_accessible_empty_list() {
        let mut tracker = Tracker::default();
        assert!(tracker.update(1, Vec::new()).is_empty());
        let first_message =
            || vec![Session::parse("小林\n[1条]\n测试消息", "session_item_lin", 601).unwrap()];
        let batch = tracker.update(1, first_message());
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].body, "测试消息");
        assert!(tracker.update(1, first_message()).is_empty());
    }
}
