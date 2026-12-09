// Values shared by the native interface and the browser's design preview.
macro_rules! design_values {
    (
        integers { $($int:ident = $int_value:literal;)* }
        decimals { $($decimal:ident = $decimal_value:literal;)* }
        colors { $($color:ident = $color_value:literal;)* }
        bounds { $($rect:ident = $rect_value:expr;)* }
        labels { $($label:ident = $label_value:literal;)* }
    ) => {
        $(pub const $int: i32 = $int_value;)*
        $(pub const $decimal: f32 = $decimal_value;)*
        $(pub const $color: u32 = $color_value;)*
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
            $(write!(output, ",\"{}\":\"#{:06x}\"", stringify!($color), $color)?;)*
            $(write!(output, ",\"{}\":{:?}", stringify!($rect), $rect)?;)*
            $(write!(output, ",\"{}\":{}", stringify!($label), json_string($label))?;)*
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
        TILE_STEP = 175;
        CHOICE_STEP = 246;
        SELECT_ROW_HEIGHT = 29;
    }
    decimals {
        DOUBLE_RADIUS = 10.0;
        SINGLE_TITLE_FONT = 12.0;
        SINGLE_BODY_FONT = 13.0;
        DOUBLE_TITLE_FONT = 11.5;
        DOUBLE_BODY_FONT = 14.0;
    }
    colors {
        CARD_FILL = 0x141c2a;
        CARD_BORDER = 0xa1bbd0;
        CARD_TITLE = 0xd7e5f5;
        CARD_BODY = 0xffffff;
        BACKGROUND = 0x151a28;
        SURFACE = 0x202739;
        EDGE = 0x343f56;
        FIELD = 0x171e2e;
        TEXT = 0xf1f5ff;
        MUTED = 0xb8c4da;
        WIDTH_ACCENT = 0x78acff;
        DURATION_ACCENT = 0xbda8ff;
        OPACITY_ACCENT = 0x6adecb;
        DEMO_FILL = 0x78acff;
        DEMO_PRESSED = 0x6497ec;
        DEMO_TEXT = 0x0e203c;
    }
    bounds {
        HEADING_RECT = [80, 23, 200, 42];
        TILE_RECT = [24, 82, 162, 113];
        TILE_LABEL_RECT = [15, 14, 134, 21];
        TILE_VALUE_RECT = [15, 37, 134, 38];
        TILE_TRACK_RECT = [12, 75, 138, 25];
        CHOICE_GROUP_RECT = [24, 207, 512, 80];
        CHOICE_LABEL_RECT = [40, 222, 233, 20];
        SELECT_RECT = [40, 245, 234, 188];
        DIVIDER_RECT = [24, 298, 512, 1];
        STATUS_DOT_RECT = [24, 322, 10, 10];
        STATUS_RECT = [42, 318, 245, 38];
        DEMO_RECT = [304, 309, 108, 36];
        ACCESS_RECT = [424, 309, 112, 36];
        STARTUP_RECT = [24, 359, 170, 34];
        SYSTEM_NOTIFICATIONS_RECT = [206, 359, 126, 34];
        UPDATES_RECT = [344, 359, 104, 34];
        VERSION_RECT = [458, 359, 78, 34];
    }
    labels {
        HEADING = "通知设置";
        WIDTH_LABEL = "卡片宽度";
        DURATION_LABEL = "停留时长";
        OPACITY_LABEL = "背景不透明度";
        DENSITY_LABEL = "排版";
        POSITION_LABEL = "位置";
        DOUBLE_LABEL = "紧凑双行";
        SINGLE_LABEL = "极简单行";
        BOTTOM_RIGHT = "右下角";
        BOTTOM_LEFT = "左下角";
        TOP_RIGHT = "右上角";
        TOP_LEFT = "左上角";
        TOP_CENTER = "顶部居中";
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
