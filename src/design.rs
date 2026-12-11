// Values shared by the native interface and the browser's design preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Language {
    #[default]
    Chinese = 0,
    English = 1,
}

impl Language {
    pub fn from_setting(setting: usize) -> Self {
        if setting == Self::English as usize {
            Self::English
        } else {
            Self::Chinese
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Text(pub &'static str, pub &'static str);

impl Text {
    pub fn get(self, language: Language) -> &'static str {
        match language {
            Language::Chinese => self.0,
            Language::English => self.1,
        }
    }
}

#[cfg(windows)]
pub fn group_summary(count: u16, language: Language) -> String {
    if language == Language::Chinese {
        format!("{count} 条新消息")
    } else {
        format!("{count} new messages")
    }
}

macro_rules! design_values {
    (
        integers { $($int:ident = $int_value:literal;)* }
        decimals { $($decimal:ident = $decimal_value:literal;)* }
        fonts { $($font:ident = $font_value:literal;)* }
        colors { $($color:ident = [$light:literal, $dark:literal];)* }
        bounds { $($rect:ident = $rect_value:expr;)* }
        labels { $($label:ident = [$zh:literal, $en:literal];)* }
    ) => {
        $(pub const $int: i32 = $int_value;)*
        $(pub const $decimal: f32 = $decimal_value;)*
        $(#[cfg(windows)]
        pub const $font: windows::core::PCWSTR = windows::core::w!($font_value);)*
        pub struct Palette { $(pub $color: u32,)* }

        pub const LIGHT: Palette = Palette { $($color: $light,)* };
        pub const DARK: Palette = Palette { $($color: $dark,)* };

        pub fn palette(light: bool) -> &'static Palette {
            if light { &LIGHT } else { &DARK }
        }
        $(pub const $rect: [i32; 4] = $rect_value;)*
        $(pub const $label: Text = Text($zh, $en);)*

        #[cfg(windows)]
        pub fn export(path: &std::path::Path) -> std::io::Result<()> {
            use std::io::Write;
            let file = std::fs::File::create(path)?;
            let mut output = std::io::BufWriter::new(file);
            write!(output, "{{\"version\":\"{}\"", env!("CARGO_PKG_VERSION"))?;
            $(write!(output, ",\"{}\":{}", stringify!($int), $int)?;)*
            $(write!(output, ",\"{}\":{}", stringify!($decimal), $decimal)?;)*
            $(write!(output, ",\"{}\":{}", stringify!($font), json_string($font_value))?;)*
            $(write!(output, ",\"{}\":{:?}", stringify!($rect), $rect)?;)*
            for (name, language) in [("zh", Language::Chinese), ("en", Language::English)] {
                write!(output, ",\"{name}\":{{")?;
                let entries = [$((stringify!($label), $label.get(language)),)*];
                for (index, (key, text)) in entries.into_iter().enumerate() {
                    let separator = if index == 0 { "" } else { "," };
                    write!(output, "{separator}\"{key}\":{}", json_string(text))?;
                }
                write!(output, "}}")?;
            }
            for (name, palette) in [("light", &LIGHT), ("dark", &DARK)] {
                write!(output, ",\"{name}\":{{")?;
                let entries = [$((stringify!($color), palette.$color),)*];
                for (index, (key, color)) in entries.into_iter().enumerate() {
                    let separator = if index == 0 { "" } else { "," };
                    write!(output, "{separator}\"{key}\":\"#{color:06x}\"")?;
                }
                write!(output, "}}")?;
            }
            writeln!(output, "}}")?;
            output.flush()
        }
    };
}

design_values! {
    integers {
        DEFAULT_WIDTH = 276;
        MIN_WIDTH = 200;
        MAX_WIDTH = 480;
        DEFAULT_DURATION = 40;
        MIN_DURATION = 20;
        MAX_DURATION = 80;
        DEFAULT_OPACITY = 94;
        MIN_OPACITY = 40;
        MAX_OPACITY = 100;
        SINGLE_HEIGHT = 34;
        DOUBLE_HEIGHT = 50;
        CARD_MARGIN = 14;
        CARD_GAP = 7;
        WINDOW_WIDTH = 616;
        WINDOW_HEIGHT = 480;
        SIDEBAR_WIDTH = 156;
        SETTINGS_FONT = 14;
        WECHAT_LABEL_FONT = 16;
        VALUE_FONT = 14;
        HEADING_FONT = 17;
        TAB_STEP = 38;
        TAB_INSET = 1;
        PAGE_ANIMATION_MS = 150;
        HOVER_MS = 150;
        UPDATE_FEEDBACK_MS = 950;
        UPDATE_FADE_HALF_MS = 60;
        ROW_GAP = 3;
        ROW_RADIUS = 10;
        LIST_PADDING = 4;
        POSITION_ROW = 0;
        REPOSITION_ROW = 1;
        DISPLAY_ROW = 2;
        HIDE_BODY_ROW = 3;
        SOUND_ROW = 4;
        LANGUAGE_ROW = 5;
        STATUS_ROW = 6;
        ACCESS_ROW = 7;
        STARTUP_ROW = 8;
        GROUP_BREAK = 10;
        DEFAULT_DISPLAY = 1;
        WIDTH_ROW = 0;
        OPACITY_ROW = 1;
        DURATION_ROW = 2;
        THEME_ROW = 3;
        DENSITY_ROW = 4;
        STACK_ROW = 5;
        RESET_ROW = 6;
        WECHAT_ROW = 0;
        SOURCE_INPUT_ROW = 1;
        SOURCE_RULE_ROW = 2;
        SOURCE_ACTION_ROW = 3;
        SOURCE_FEEDBACK_ROW = 4;
    }
    decimals {
        DOUBLE_RADIUS = 12.0;
        SINGLE_TITLE_FONT = 12.0;
        SINGLE_BODY_FONT = 13.0;
        DOUBLE_TITLE_FONT = 11.5;
        DOUBLE_BODY_FONT = 14.0;
    }
    fonts {
        UI_TEXT_FACE = "Segoe UI Variable Text";
        UI_DISPLAY_FACE = "Segoe UI Variable Display";
    }
    colors {
        background = [0xfbfbfd, 0x161618];
        sidebar = [0xf2f2f5, 0x1c1c1f];
        sidebar_border = [0xe4e4e8, 0x2e2e31];
        list = [0xf2f2f6, 0x1e1e21];
        field = [0xe5e5ea, 0x2a2a2e];
        control_text = [0x3a3a40, 0xceced4];
        text = [0x3a3a40, 0xc6c6cc];
        muted = [0x7a7a82, 0x7d7d85];
        hover_row = [0xffffff, 0x2c2c33];
        hover_text = [0x111114, 0xffffff];
        hover_muted = [0x5a5a62, 0xb0b0ba];
        hover_field = [0xf2f2f7, 0x47474e];
        tertiary = [0x8a8a92, 0x5e5e66];
        blue = [0x007aff, 0x0a84ff];
        brand_fill = [0xd3dff1, 0x12263b];
        brand_hover = [0xffffff, 0x113357];
        tab_track = [0xe0e0e6, 0x1f1f23];
        selection = [0xffffff, 0x323238];
        tab_text = [0x1c1c1e, 0xf5f5f7];
        tab_muted = [0x6e6e73, 0x85858d];
        pressed = [0xdcdce2, 0x505057];
        focus = [0x6e6e73, 0x85858d];
        switch_off = [0xd2d2da, 0x2e2e33];
        switch_on = [0x34c759, 0x30d158];
        success = [0x1c6e38, 0x83db97];
        warning = [0x954a09, 0xffbe73];
        error = [0xa02b37, 0xffa1aa];
        card_fill = [0xffffff, 0x1f1f23];
        card_border = [0xc9c9d1, 0x45454c];
        card_title = [0x49494e, 0xc6c6cc];
        card_body = [0x202532, 0xf3f5f9];
        card_shadow = [0xfffdfa, 0x161820];
    }
    bounds {
        HEADING_RECT = [178, 10, 412, 34];
        HEADING_ICON_RECT = [20, 11, 30, 30];
        SAMPLE_TEST_RECT = [489, WINDOW_HEIGHT - 42, 106, 30];
        TAB_RECT = [10, 50, 136, 34];
        ROW_RECT = [180, 54, 411, 38];
        ROW_LABEL_RECT = [10, 0, 215, ROW_RECT[3]];
        ROW_VALUE_RECT = [168, 0, 58, ROW_RECT[3]];
        ROW_CONTROL_RECT = [237, 4, 164, 30];
        STATUS_TITLE_RECT = [10, 2, 220, 18];
        STATUS_DOT_RECT = [10, 25, 6, 6];
        STATUS_RECT = [21, 20, 210, 17];
        VERSION_RECT = [20, WINDOW_HEIGHT - 37, 116, 24];
        UPDATE_RECT = [10, WINDOW_HEIGHT - 68, 136, 26];
    }
    labels {
        HEADING = ["通知设置", "Notification settings"];
        GENERAL_LABEL = ["通用", "General"];
        APPEARANCE_LABEL = ["外观", "Appearance"];
        GMSG_LABEL = ["应用", "Apps"];
        NOTIFICATION_SECTION_LABEL = ["Windows 通知", "Windows notifications"];
        SAMPLE_TEST_LABEL = ["测试通知", "Test notification"];
        WECHAT_ALERTS_LABEL = ["微信消息提醒", "WeChat alerts"];
        WECHAT_WAITING = ["等待会话列表", "Waiting for chats"];
        WECHAT_READY = ["会话预览可读", "Chat previews available"];
        HIDE_BODY_LABEL = ["隐藏正文", "Hide message text"];
        HIDDEN_BODY = ["正文已隐藏", "Message text hidden"];
        SOUND_LABEL = ["GMsg 提示音", "GMsg sound"];
        SOUND_OFF = ["关闭", "Off"];
        STACK_LABEL = ["最多显示", "Maximum cards"];
        RESET_APPEARANCE = ["恢复外观默认", "Reset appearance"];
        SHOW_PRIMARY = ["主屏幕", "Primary screen"];
        FOLLOW_POINTER = ["跟随鼠标", "Follow pointer"];
        SOURCE_INPUT = ["通知来源 ID 或 .exe", "Notification sender ID or .exe"];
        SOURCE_LAST = ["使用最近来源", "Use last sender"];
        SOURCE_ADD = ["添加规则", "Add rule"];
        SOURCE_RULE = ["应用规则", "Application rule"];
        SOURCE_EMPTY = ["没有已添加的规则", "No application rules"];
        SOURCE_ERROR = ["无法保存，检查来源 ID 或规则数量", "Could not save the rule. Check the sender ID or rule limit."];
        SOURCE_HIDE = ["隐藏正文", "Hide text"];
        SOURCE_MUTED = ["取消静音", "Unmute"];
        SOURCE_MUTE = ["静音 1 小时", "Mute 1h"];
        SOURCE_BLOCK = ["屏蔽", "Block"];
        SOURCE_UNBLOCK = ["取消屏蔽", "Unblock"];
        SOURCE_REMOVE = ["移除", "Remove"];
        SOURCE_SHOW = ["显示正文", "Show text"];
        WECHAT_NAME = ["微信", "WeChat"];
        WECHAT_SAMPLE_SENDER = ["小林", "Lin"];
        WECHAT_SAMPLE_BODY = ["我把新的设计稿发给你了，有空看一下。", "I sent the new design. Take a look when you can."];
        WIDTH_LABEL = ["卡片宽度", "Card width"];
        DURATION_LABEL = ["停留时长", "Display time"];
        OPACITY_LABEL = ["背景不透明度", "Background opacity"];
        THEME_LABEL = ["主题", "Theme"];
        THEME_SYSTEM = ["跟随系统", "Follow system"];
        THEME_LIGHT = ["浅色", "Light"];
        THEME_DARK = ["深色", "Dark"];
        DENSITY_LABEL = ["排版", "Layout"];
        POSITION_LABEL = ["位置", "Position"];
        DOUBLE_LABEL = ["紧凑双行", "Two lines"];
        SINGLE_LABEL = ["极简单行", "Single line"];
        BOTTOM_RIGHT = ["右下角", "Bottom right"];
        BOTTOM_LEFT = ["左下角", "Bottom left"];
        TOP_RIGHT = ["右上角", "Top right"];
        TOP_LEFT = ["左上角", "Top left"];
        CUSTOM_LABEL = ["自定义…", "Custom…"];
        REPOSITION_LABEL = ["重新选择位置", "Set position"];
        REPOSITION_TITLE = ["自定义位置", "Custom position"];
        POSITION_PICK_HINT = ["移动鼠标预览，点击确认，按 Esc 取消", "Move to preview. Click to confirm or press Esc to cancel."];
        DEMO_LABEL = ["发送样张", "Send sample"];
        STARTUP_LABEL = ["开机自启", "Auto-start"];
        ACCESS_LABEL = ["通知权限", "Notification access"];
        DISPLAY_LABEL = ["通知显示器", "Notification display"];
        DISPLAY_NAME = ["显示器", "Display"];
        SYSTEM_NOTIFICATIONS_ACTION = ["打开设置", "Open settings"];
        UPDATES_LABEL = ["检查更新", "Check for updates"];
        UPDATES_OPENING = ["正在打开…", "Opening releases…"];
        PREVIEW_STATUS = ["便携预览 · 安装后可读取通知", "Portable preview · Install to read notifications"];
        CONNECTED_STATUS = ["已连接 Windows 系统通知", "Connected to Windows notifications"];
        CONSENT_STATUS = ["请允许 GMsg 读取 Windows 通知", "Allow GMsg to read Windows notifications"];
        DENIED_STATUS = ["请在 Windows 设置中允许通知访问", "Allow notification access in Windows Settings"];
        WAITING_STATUS = ["正在等待 Windows 通知访问权限…", "Waiting for notification access…"];
        RETRY_STATUS = ["暂时无法连接 Windows 通知服务", "Couldn't connect to Windows notifications"];
        CONSENT_BUTTON = ["通知访问", "Allow access"];
        DENIED_BUTTON = ["通知权限设置", "Open permissions"];
        RETRY_BUTTON = ["重试连接", "Try again"];
        LANGUAGE_LABEL = ["语言", "Language"];
        CHINESE_LABEL = ["简体中文", "Simplified Chinese"];
        ENGLISH_LABEL = ["English", "English"];
        STARTUP_ON = ["开", "On"];
        STARTUP_OFF = ["关", "Off"];
        STARTUP_UNAVAILABLE = ["安装后可用", "Install first"];
        STARTUP_MANAGED = ["系统管理", "Managed"];
        STARTUP_CHECKING = ["读取中", "Checking"];
        SECONDS_UNIT = ["秒", "s"];
        DND_STATUS = ["Windows 勿扰已开启 · 暂停弹卡", "Windows Do Not Disturb is on · Cards paused"];
        PAUSED_STATUS = ["GMsg 已暂停 · 从托盘恢复通知", "GMsg is paused · Resume from the system tray"];
        RESUME_LABEL = ["恢复通知", "Resume notifications"];
        PAUSE_HOUR = ["静音 1 小时", "Mute for one hour"];
        PAUSE_TODAY = ["今天静音", "Mute until midnight"];
        PAUSE_UNTIL_RESUMED = ["静音直到手动恢复", "Mute until resumed"];
        RECENT_LABEL = ["最近通知", "Recent notifications"];
        RECENT_EMPTY = ["暂无最近通知", "No recent notifications"];
        RECENT_READ = ["全部已读", "Mark all as read"];
        QUIT_LABEL = ["退出", "Quit"];
        LINK_ERROR = ["Windows 无法打开此页面。", "Windows couldn't open this page."];
        POSITION_PICK_TITLE = ["选择位置", "Choose a position"];
        POSITION_PREVIEW_TITLE = ["位置预览", "Position preview"];
        SAMPLE_APP = ["示例应用", "Example app"];
        SAMPLE_TITLE = ["示例消息", "Sample message"];
        SAMPLE_BODY = ["这是一条用来预览样式的通知。", "This notification previews your card settings."];
    }
}

#[cfg(windows)]
fn json_string(value: &str) -> String {
    use std::fmt::Write;
    let mut escaped = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\0'..='\x1f' => write!(escaped, "\\u{:04x}", character as u32).unwrap(),
            _ => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}
