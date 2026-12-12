//! Export synthetic cards and native stack motion without opening windows.
use super::*;
use crate::core::stack;
use std::io::Write;

pub(super) fn export(dir: &Path) -> std::result::Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let canvas = render::Canvas::new()?;
    let config = Config {
        width: 368,
        single: false,
        ..Config::default()
    };
    let dpi = 192;
    let front = Placement {
        x: 0,
        y: 300,
        width: px(config.width, dpi),
        height: px(config.height(), dpi),
    };
    let style = render::CardStyle::new(config, false);
    for (lang, suffix) in [(Language::Chinese, "zh-CN"), (Language::English, "en")] {
        for (i, sample) in [0, 1, 3].into_iter().enumerate() {
            let mut notice = Notice::sample(sample, lang);
            if lang == Language::English {
                match sample {
                    0 => notice.body = "Can we review the draft at 3?".into(),
                    1 => {
                        notice.title = "Focus time".into();
                        notice.body = "Your session starts in 10 minutes.".into();
                    }
                    _ => {}
                }
            }
            for pinned in [false, true] {
                let card = style.with_state(None, pinned).expanded(true);
                canvas
                    .paint(front, dpi, card, &notice)?
                    .export(&dir.join(format!("{suffix}-{i}-{pinned}.bgra")))?;
            }
            if i > 0 && lang == Language::Chinese {
                let edge = Placement {
                    height: px(7, dpi),
                    width: front.width - px(16 * i as i32, dpi),
                    ..front
                };
                canvas
                    .paint(edge, dpi, style.edge(i, true), &notice)?
                    .export(&dir.join(format!("edge-{i}.bgra")))?;
            }
        }
    }
    let mut timeline = std::fs::File::create(dir.join("spread.csv"))?;
    let mut spread = stack::Spread::default();
    let work = Rect {
        left: 0,
        top: 0,
        right: 960,
        bottom: 540,
    };
    for now in (0..=4000).step_by(20) {
        spread.set(now, (900..3360).contains(&now), true);
        write!(timeline, "{now}")?;
        for i in 1..=2 {
            let amount = spread.fraction(now, i);
            let offset = (front.height + px(design::CARD_GAP, dpi)) * i as i32;
            let layer = stack::layer(front, front.height, i, offset, true, amount, dpi, work);
            write!(timeline, ",{},{amount}", front.y - layer.y)?;
        }
        writeln!(timeline)?;
    }
    Ok(())
}
