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
        WINDOW_WIDTH = 560;
        WINDOW_HEIGHT = 472;
        SETTINGS_FONT = 14;
        VALUE_FONT = 14;
        HEADING_FONT = 22;
        TAB_STEP = 174;
        PAGE_ANIMATION_MS = 150;
        PAGE_SLIDE = 8;
        UPDATE_FEEDBACK_MS = 950;
        UPDATE_FADE_HALF_MS = 60;
        HEADING_BAND_HEIGHT = 72;
        LANGUAGE_ROW = 0;
        STARTUP_ROW = 1;
        GENERAL_GROUP_GAP = 8;
        UPDATES_ROW = 2;
        STATUS_ROW = 3;
        DISPLAY_ROW = 4;
        ACCESS_ROW = 5;
        WIDTH_ROW = 0;
        OPACITY_ROW = 1;
        DURATION_ROW = 2;
        THEME_ROW = 3;
        DENSITY_ROW = 4;
        POSITION_ROW = 5;
        REPOSITION_ROW = 6;
        WECHAT_ROW = 0;
    }
    decimals {
        DOUBLE_RADIUS = 10.0;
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
        background = [0xf6f4f0, 0x1b1d22];
        banner = [0xe8eef8, 0x252d3e];
        surface = [0xfffdfa, 0x2a2d34];
        field = [0xfdfbf8, 0x23262d];
        edge = [0xd4d1cc, 0x484d58];
        control_edge = [0x787882, 0x808492];
        text = [0x202532, 0xf3f5f9];
        muted = [0x484f5c, 0xc4c9d4];
        blue = [0x104fa0, 0x9ac8ff];
        selection = [0xd4e4fa, 0x30486a];
        pressed = [0xe9e7e4, 0x383c46];
        success = [0x1c6e38, 0x83db97];
        warning = [0x954a09, 0xffbe73];
        error = [0xa02b37, 0xffa1aa];
        primary_fill = [0x154f9f, 0x9ac8ff];
        primary_pressed = [0x11417f, 0x80b7f6];
        primary_text = [0xffffff, 0x132744];
        card_fill = [0xfdfbf7, 0x262b34];
        card_border = [0x7e8189, 0x9aabbe];
        card_title = [0x424a59, 0xd3ddee];
        card_body = [0x202532, 0xf3f5f9];
        card_shadow = [0xfffdfa, 0x161820];
    }
    bounds {
        HEADING_RECT = [80, 23, 350, 42];
        HEADING_ICON_RECT = [24, 23, 42, 42];
        SAMPLE_TEST_RECT = [430, 28, 106, 32];
        TAB_RECT = [24, 80, 164, 36];
        ROW_RECT = [24, 126, 512, 43];
        ROW_LABEL_RECT = [0, 0, 270, ROW_RECT[3]];
        ROW_VALUE_RECT = [272, 0, 60, ROW_RECT[3]];
        ROW_CONTROL_RECT = [340, 5, 172, 33];
        STATUS_TITLE_RECT = [0, 3, 332, 20];
        STATUS_DOT_RECT = [0, 28, 7, 7];
        STATUS_RECT = [12, 23, 320, 17];
        ROW_DETAIL_RECT = [0, 23, 332, 17];
        DIVIDER_RECT = [24, WINDOW_HEIGHT - 36, 512, 1];
        VERSION_RECT = [458, WINDOW_HEIGHT - 32, 78, 24];
    }
    labels {
        HEADING = ["通知设置", "Notification settings"];
        GENERAL_LABEL = ["通用", "General"];
        APPEARANCE_LABEL = ["外观", "Appearance"];
        GMSG_LABEL = ["GMsg 专属", "GMsg"];
        NOTIFICATION_SECTION_LABEL = ["Windows 通知", "Windows notifications"];
        SAMPLE_TEST_LABEL = ["样张测试", "Test sample"];
        WECHAT_ALERTS_LABEL = ["微信消息提醒", "WeChat alerts"];
        WECHAT_ALERTS_HINT = ["显示发件人和消息预览", "Shows the sender and message preview"];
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
        DISPLAY_AUTO = ["自动", "Auto"];
        DISPLAY_FIXED = ["固定", "Fixed"];
        DISPLAY_NAME = ["显示器", "Display"];
        SYSTEM_NOTIFICATIONS_ACTION = ["打开设置", "Open settings"];
        UPDATES_TITLE = ["软件更新", "Software updates"];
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
        PAUSE_LABEL = ["暂停通知", "Pause notifications"];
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
