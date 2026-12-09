// Values shared by the native interface and the browser's design preview.
macro_rules! design_values {
    (
        integers { $($int:ident = $int_value:literal;)* }
        decimals { $($decimal:ident = $decimal_value:literal;)* }
        colors { $($color:ident = [$light:literal, $dark:literal];)* }
        bounds { $($rect:ident = $rect_value:expr;)* }
        labels { $($label:ident = $label_value:literal;)* }
    ) => {
        $(pub const $int: i32 = $int_value;)*
        $(pub const $decimal: f32 = $decimal_value;)*
        pub struct Palette { $(pub $color: u32,)* }

        pub const LIGHT: Palette = Palette { $($color: $light,)* };
        pub const DARK: Palette = Palette { $($color: $dark,)* };

        pub fn palette(light: bool) -> &'static Palette {
            if light { &LIGHT } else { &DARK }
        }
        $(pub const $rect: [i32; 4] = $rect_value;)*
        $(pub const $label: &str = $label_value;)*

        #[cfg(windows)]
        pub fn export(path: &std::path::Path) -> std::io::Result<()> {
            use std::io::Write;
            let file = std::fs::File::create(path)?;
            let mut output = std::io::BufWriter::new(file);
            write!(output, "{{\"version\":\"{}\"", env!("CARGO_PKG_VERSION"))?;
            $(write!(output, ",\"{}\":{}", stringify!($int), $int)?;)*
            $(write!(output, ",\"{}\":{}", stringify!($decimal), $decimal)?;)*
            $(write!(output, ",\"{}\":{:?}", stringify!($rect), $rect)?;)*
            $(write!(output, ",\"{}\":{}", stringify!($label), json_string($label))?;)*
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
        WINDOW_HEIGHT = 411;
        SETTINGS_FONT = 14;
        VALUE_FONT = 26;
        HEADING_FONT = 22;
        TILE_STEP = 264;
        TAB_STEP = 174;
        CHOICE_STEP = 164;
        SELECT_ROW_HEIGHT = 29;
        HEADING_BAND_HEIGHT = 72;
    }
    decimals {
        DOUBLE_RADIUS = 10.0;
        SINGLE_TITLE_FONT = 12.0;
        SINGLE_BODY_FONT = 13.0;
        DOUBLE_TITLE_FONT = 11.5;
        DOUBLE_BODY_FONT = 14.0;
    }
    colors {
        background = [0xf6f4f0, 0x1b1d22];
        banner = [0xe8eef8, 0x252d3e];
        surface = [0xfffdfa, 0x2a2d34];
        notice_surface = [0xecf1f8, 0x2a3444];
        field = [0xfdfbf8, 0x23262d];
        edge = [0xd4d1cc, 0x484d58];
        control_edge = [0x787882, 0x808492];
        text = [0x202532, 0xf3f5f9];
        muted = [0x484f5c, 0xc4c9d4];
        blue = [0x104fa0, 0x9ac8ff];
        purple = [0x623194, 0xd9baff];
        teal = [0x075b54, 0x8fe2d1];
        width_surface = [0xe5effd, 0x24354e];
        duration_surface = [0xf1e7fa, 0x352a45];
        opacity_surface = [0xe2f3ed, 0x203932];
        selection = [0xd4e4fa, 0x30486a];
        pressed = [0xe9e7e4, 0x383c46];
        success = [0x1c6e38, 0x83db97];
        warning = [0x954a09, 0xffbe73];
        error = [0xa02b37, 0xffa1aa];
        demo_fill = [0x154f9f, 0x9ac8ff];
        demo_pressed = [0x11417f, 0x80b7f6];
        demo_text = [0xffffff, 0x132744];
        card_fill = [0xfdfbf7, 0x262b34];
        card_border = [0x7e8189, 0x9aabbe];
        card_title = [0x424a59, 0xd3ddee];
        card_body = [0x202532, 0xf3f5f9];
        card_shadow = [0xfffdfa, 0x161820];
    }
    bounds {
        HEADING_RECT = [80, 23, 200, 42];
        HEADING_ICON_RECT = [24, 23, 42, 42];
        TAB_RECT = [24, 80, 164, 36];
        TILE_RECT = [24, 132, 248, 106];
        TILE_LABEL_RECT = [15, 14, 134, 21];
        TILE_VALUE_RECT = [15, 37, 134, 38];
        TILE_TRACK_RECT = [12, 72, 224, 25];
        CHOICE_GROUP_RECT = [24, 250, 512, 80];
        CHOICE_LABEL_RECT = [40, 260, 152, 20];
        SELECT_RECT = [40, 282, 152, 224];
        REPOSITION_RECT = [400, 332, 120, 29];
        APP_SECTION_RECT = [288, 132, 248, 106];
        APP_HEADING_RECT = [304, 139, 210, 21];
        NOTIFICATION_SECTION_RECT = [24, 250, 512, 105];
        NOTIFICATION_HEADING_RECT = [40, 258, 327, 21];
        SAMPLE_SECTION_RECT = [24, 132, 512, 92];
        SAMPLE_HEADING_RECT = [40, 141, 328, 21];
        DIVIDER_RECT = [24, 367, 512, 1];
        STATUS_DOT_RECT = [40, 288, 10, 10];
        STATUS_RECT = [56, 281, 328, 24];
        DEMO_RECT = [40, 170, 108, 36];
        ACCESS_RECT = [400, 281, 120, 34];
        STARTUP_RECT = [304, 163, 170, 31];
        SYSTEM_NOTIFICATIONS_RECT = [40, 312, 132, 33];
        UPDATES_RECT = [304, 200, 104, 30];
        VERSION_RECT = [458, 374, 78, 26];
    }
    labels {
        HEADING = "通知设置";
        GENERAL_LABEL = "通用";
        APPEARANCE_LABEL = "外观";
        GMSG_LABEL = "GMsg 专属";
        APP_SECTION_LABEL = "应用";
        NOTIFICATION_SECTION_LABEL = "Windows 通知";
        SAMPLE_SECTION_LABEL = "样张";
        WIDTH_LABEL = "卡片宽度";
        DURATION_LABEL = "停留时长";
        OPACITY_LABEL = "背景不透明度";
        THEME_LABEL = "主题";
        THEME_SYSTEM = "跟随系统";
        THEME_LIGHT = "浅色";
        THEME_DARK = "深色";
        DENSITY_LABEL = "排版";
        POSITION_LABEL = "位置";
        DOUBLE_LABEL = "紧凑双行";
        SINGLE_LABEL = "极简单行";
        BOTTOM_RIGHT = "右下角";
        BOTTOM_LEFT = "左下角";
        TOP_RIGHT = "右上角";
        TOP_LEFT = "左上角";
        TOP_CENTER = "顶部居中";
        CUSTOM_LABEL = "自定义…";
        REPOSITION_LABEL = "重新选择位置";
        POSITION_PICK_HINT = "点击桌面选择卡片中心位置，按 Esc 取消";
        DEMO_LABEL = "发送样张";
        STARTUP_LABEL = "开机自启";
        SYSTEM_NOTIFICATIONS_LABEL = "系统通知设置";
        UPDATES_LABEL = "检查更新";
        PREVIEW_STATUS = "便携预览 · 安装后可读取通知";
        CONNECTED_STATUS = "已连接 Windows 系统通知";
        CONSENT_STATUS = "请允许 GMsg 读取 Windows 通知";
        DENIED_STATUS = "请在 Windows 设置中允许通知访问";
        WAITING_STATUS = "正在等待 Windows 通知访问权限…";
        RETRY_STATUS = "暂时无法连接 Windows 通知服务";
        CONSENT_BUTTON = "通知访问";
        DENIED_BUTTON = "通知权限设置";
        RETRY_BUTTON = "重试连接";
    }
}

impl Palette {
    pub fn slider_colors(&self) -> [u32; 3] {
        [self.blue, self.purple, self.teal]
    }

    pub fn slider_surfaces(&self) -> [u32; 3] {
        [
            self.width_surface,
            self.duration_surface,
            self.opacity_surface,
        ]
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
