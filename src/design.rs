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
        DEFAULT_DURATION = 50;
        MIN_DURATION = 10;
        MAX_DURATION = 80;
        DEFAULT_OPACITY = 100;
        MIN_OPACITY = 40;
        MAX_OPACITY = 100;
        SINGLE_HEIGHT = 44;
        DOUBLE_HEIGHT = 54;
        CARD_MARGIN = 20;
        CARD_BOTTOM_GAP = 5;
        CARD_GAP = 8;
        WINDOW_WIDTH = 660;
        WINDOW_HEIGHT = 566;
        SIDEBAR_WIDTH = 150;
        SETTINGS_FONT = 14;
        VALUE_FONT = 13;
        HEADING_FONT = 18;
        TAB_STEP = 38;
        TAB_INSET = 0;
        PAGE_ANIMATION_MS = 240;
        HOVER_MS = 150;
        UPDATE_FEEDBACK_MS = 950;
        UPDATE_FADE_HALF_MS = 60;
        ROW_GAP = 2;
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
        GROUP_BREAK = 34;
        DEFAULT_DISPLAY = 1;
        WIDTH_ROW = 3;
        OPACITY_ROW = 4;
        DURATION_ROW = 5;
        THEME_ROW = 0;
        DENSITY_ROW = 1;
        STACK_ROW = 2;
        RESET_ROW = 6;
        SOURCE_INPUT_ROW = 1;
        SOURCE_RULE_ROW = 2;
        SOURCE_ACTION_ROW = 3;
        SOURCE_FEEDBACK_ROW = 4;
    }
    decimals {
        DOUBLE_RADIUS = 12.0;
        SINGLE_TITLE_FONT = 12.0;
        SINGLE_BODY_FONT = 13.0;
        DOUBLE_TITLE_FONT = 12.0;
        DOUBLE_BODY_FONT = 13.0;
    }
    fonts {
        UI_TEXT_FACE = "Microsoft YaHei UI";
        UI_DISPLAY_FACE = "Segoe UI";
    }
    colors {
        background = [0xfbfbfd, 0x161618];
        sidebar = [0xf2f2f5, 0x1c1c1f];
        sidebar_border = [0xe4e4e8, 0x2e2e31];
        list = [0xf2f2f6, 0x1e1e21];
        field = [0xe5e5ea, 0x2a2a2e];
        control_text = [0x3a3a40, 0xceced4];
        text = [0x3a3a3c, 0xd1d1d6];
        muted = [0x515d70, 0xb9c0cb];
        hover_row = [0xffffff, 0x2a2a2f];
        hover_text = [0x111114, 0xffffff];
        hover_muted = [0x5a5a62, 0xb0b0ba];
        hover_field = [0xf2f2f7, 0x47474e];
        tertiary = [0x596375, 0xa4adbc];
        blue = [0x095ab7, 0x81beff];
        brand_fill = [0xd3dff1, 0x12263b];
        brand_hover = [0xffffff, 0x113357];
        tab_track = [0xe0e0e6, 0x1f1f23];
        selection = [0xd8e9ff, 0x203854];
        tab_text = [0x1d1d1f, 0xf5f5f7];
        tab_muted = [0x515d70, 0xb9c0cb];
        pressed = [0xdcdce2, 0x505057];
        focus = [0x6e6e73, 0x85858d];
        switch_off = [0xd1d1d6, 0x39393d];
        switch_on = [0x1065d4, 0x226bd6];
        success = [0x1c6e38, 0x83db97];
        warning = [0x954a09, 0xffbe73];
        error = [0xa02b37, 0xffa1aa];
        card_fill = [0xffffff, 0x1f1f23];
        card_border = [0xc9c9d1, 0x45454c];
        card_title = [0x515d70, 0xb9c0cb];
        card_body = [0x1d1d1f, 0xf5f5f7];
        card_shadow = [0xfffdfa, 0x161820];
    }
    bounds {
        HEADING_RECT = [172, 10, 292, 34];
        HEADING_ICON_RECT = [18, 18, 24, 24];
        SAMPLE_TEST_RECT = [502, WINDOW_HEIGHT - 46, 136, 32];
        TAB_RECT = [10, 58, 130, 34];
        ROW_RECT = [176, 58, 458, 42];
        ROW_LABEL_RECT = [10, 0, 185, ROW_RECT[3]];
        ROW_VALUE_RECT = [196, 0, 64, ROW_RECT[3]];
        ROW_CONTROL_RECT = [269, 5, 179, 32];
        STATUS_TITLE_RECT = [10, 2, 220, 18];
        STATUS_DOT_RECT = [10, 25, 6, 6];
        STATUS_RECT = [21, 20, 210, 17];
        VERSION_RECT = [20, WINDOW_HEIGHT - 37, 116, 24];
        UPDATE_RECT = [14, WINDOW_HEIGHT - 42, 122, 28];
    }
    labels {
        HEADING = ["通知设置", "Notification settings"];
        GENERAL_LABEL = ["通用", "General"];
        APPEARANCE_LABEL = ["外观", "Appearance"];
        GMSG_LABEL = ["应用", "Apps"];
        NOTIFICATION_SECTION_LABEL = ["Windows 通知", "Windows notifications"];
        SAMPLE_TEST_LABEL = ["测试通知", "Test notification"];
        HIDE_BODY_LABEL = ["隐藏正文", "Hide message text"];
        HIDDEN_BODY = ["收到一条新消息", "Message text hidden"];
        SOUND_LABEL = ["GMsg 提示音", "GMsg sound"];
        SOUND_OFF = ["关闭", "Off"];
        STACK_LABEL = ["同时显示通知", "Maximum cards"];
        RESET_APPEARANCE = ["恢复默认外观", "Reset appearance"];
        SHOW_PRIMARY = ["主屏幕", "Primary screen"];
        SOURCE_INPUT = ["应用名或进程，如 QQ.exe", "App or process, e.g. QQ.exe"];
        SOURCE_LAST = ["使用最近来源", "Use last sender"];
        SOURCE_ADD = ["添加", "Add"];
        SOURCE_RULE = ["应用规则", "Application rule"];
        SOURCE_EMPTY = ["尚未添加自定义应用", "No custom apps yet"];
        SOURCE_ERROR = ["无法保存，检查来源 ID 或规则数量", "Could not save the rule. Check the sender ID or rule limit."];
        SOURCE_HIDE = ["隐藏正文", "Hide text"];
        SOURCE_MUTED = ["取消静音", "Unmute"];
        SOURCE_MUTE = ["静音 1 小时", "Mute 1h"];
        SOURCE_BLOCK = ["屏蔽", "Block"];
        SOURCE_UNBLOCK = ["取消屏蔽", "Unblock"];
        SOURCE_REMOVE = ["移除", "Remove"];
        SOURCE_SHOW = ["显示正文", "Show text"];
        WIDTH_LABEL = ["卡片宽度", "Card width"];
        DURATION_LABEL = ["停留时长", "Display time"];
        OPACITY_LABEL = ["背景不透明度", "Background opacity"];
        THEME_LABEL = ["主题模式", "Theme"];
        THEME_SYSTEM = ["跟随系统", "Follow system"];
        THEME_LIGHT = ["浅色", "Light"];
        THEME_DARK = ["深色", "Dark"];
        DENSITY_LABEL = ["卡片样式", "Layout"];
        POSITION_LABEL = ["显示位置", "Position"];
        DOUBLE_LABEL = ["双行", "Two lines"];
        SINGLE_LABEL = ["单行", "Single line"];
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
        DISPLAY_LABEL = ["显示屏幕", "Notification display"];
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
