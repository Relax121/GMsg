use windows::{
    core::w,
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
};

use super::{wide, REGISTRY};

const KEY: windows::core::PCWSTR = w!("SourceRules");
pub(super) const LIMIT: usize = 12;
const MAX_BYTES: u32 = 8192;

#[derive(Clone)]
pub(super) struct Rule {
    pub sender: String,
    pub hide_body: bool,
    pub blocked: bool,
    pub mute_until: Option<u64>,
}

impl Rule {
    pub fn new(sender: &str) -> Option<Self> {
        let sender = sender.trim();
        if sender.is_empty() || sender.len() > 200 || sender.chars().any(char::is_control) {
            return None;
        }
        Some(Self {
            sender: sender.into(),
            hide_body: false,
            blocked: false,
            mute_until: None,
        })
    }

    pub fn muted(&self, now: u64) -> bool {
        self.mute_until.is_some_and(|until| now < until)
    }
}

pub(super) fn find<'a>(rules: &'a [Rule], source: &str) -> Option<&'a Rule> {
    rules.iter().find(|rule| {
        let id = &rule.sender;
        id.eq_ignore_ascii_case(source)
            || id
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("exe"))
                && source
                    .rsplit(['\\', '/'])
                    .next()
                    .is_some_and(|exe| id.eq_ignore_ascii_case(exe))
    })
}

pub(super) fn read() -> Vec<Rule> {
    let mut bytes = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            REGISTRY,
            KEY,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS || !(2..=MAX_BYTES).contains(&bytes) || bytes % 2 != 0 {
        return Vec::new();
    }
    let mut units = vec![0u16; bytes as usize / 2];
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            REGISTRY,
            KEY,
            RRF_RT_REG_SZ,
            None,
            Some(units.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS {
        return Vec::new();
    }
    let text = String::from_utf16_lossy(&units);
    let mut rules = Vec::new();
    for line in text.trim_end_matches('\0').lines().take(LIMIT) {
        let Some((flags, sender)) = line.split_once('\t') else {
            continue;
        };
        let Some(mut rule) = Rule::new(sender) else {
            continue;
        };
        if find(&rules, &rule.sender).is_some() {
            continue;
        }
        let Ok(flags @ 0..=3) = flags.parse::<u8>() else {
            continue;
        };
        rule.hide_body = flags & 1 != 0;
        rule.blocked = flags & 2 != 0;
        rules.push(rule);
    }
    rules
}

pub(super) fn write(rules: &[Rule]) -> bool {
    use std::fmt::Write;
    let mut text = String::new();
    for rule in rules {
        let flags = u8::from(rule.hide_body) | (u8::from(rule.blocked) << 1);
        let _ = writeln!(text, "{flags}\t{}", rule.sender);
    }
    let units = wide(&text);
    let bytes = (units.len() * size_of::<u16>()) as u32;
    bytes <= MAX_BYTES
        && unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                REGISTRY,
                KEY,
                REG_SZ.0,
                Some(units.as_ptr().cast()),
                bytes,
            ) == ERROR_SUCCESS
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_sender_ids_and_executables_without_matching_unrelated_names() {
        let rules = [
            Rule::new("Example.Notifier!App").unwrap(),
            Rule::new("chat.exe").unwrap(),
        ];
        assert!(find(&rules, "example.notifier!App").is_some());
        assert!(find(&rules, r"C:\Apps\Chat.exe").is_some());
        assert!(find(&rules, "another-chat.exe").is_none());
        assert!(Rule::new("name\tinvalid").is_none());
    }
}
