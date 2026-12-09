use crate::design;

pub const LIMIT: usize = 3;
pub const ENTER_MS: u64 = 160;
pub const FADE_MS: u64 = 180;
pub const OVERFLOW_MS: u64 = 120;
pub const CLICK_GUARD_MS: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
    TopCenter,
    Custom,
}

impl Anchor {
    pub const ALL: [Self; 6] = [
        Self::BottomRight,
        Self::BottomLeft,
        Self::TopRight,
        Self::TopLeft,
        Self::TopCenter,
        Self::Custom,
    ];

    pub fn bottom(self) -> bool {
        matches!(self, Self::BottomRight | Self::BottomLeft | Self::Custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub width: i32,
    pub card_height: Option<i32>,
    pub duration_tenths: i32,
    pub opacity: i32,
    pub single: bool,
    pub anchor: Anchor,
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: design::DEFAULT_WIDTH,
            card_height: None,
            duration_tenths: design::DEFAULT_DURATION,
            opacity: design::DEFAULT_OPACITY,
            single: true,
            anchor: Anchor::BottomRight,
            theme: Theme::System,
        }
    }
}

impl Config {
    pub fn encode(self) -> u32 {
        self.width as u32
            | (self.duration_tenths as u32 / 10) << 10
            | (self.opacity as u32) << 14
            | u32::from(self.single) << 21
            | (self.anchor as u32) << 22
            | (self.duration_tenths as u32 % 10) << 25
            | (self.theme as u32) << 29
    }

    pub fn decode(bits: u32) -> Option<Self> {
        let width = (bits & 1023) as i32;
        let seconds = ((bits >> 10) & 15) as i32;
        // Older preferences left the fractional digits at zero.
        let tenths = ((bits >> 25) & 15) as i32;
        let duration_tenths = seconds * 10 + tenths;
        let opacity = ((bits >> 14) & 127) as i32;
        let anchor = *Anchor::ALL.get(((bits >> 22) & 7) as usize)?;
        let theme = *Theme::ALL.get(((bits >> 29) & 3) as usize)?;
        if bits >> 31 != 0
            || !(design::MIN_WIDTH..=design::MAX_WIDTH).contains(&width)
            || tenths > 9
            || !(design::MIN_DURATION..=design::MAX_DURATION).contains(&duration_tenths)
            || !(design::MIN_OPACITY..=design::MAX_OPACITY).contains(&opacity)
        {
            return None;
        }
        Some(Self {
            width,
            card_height: None,
            duration_tenths,
            opacity,
            single: bits & (1 << 21) != 0,
            anchor,
            theme,
        })
    }

    pub fn duration_ms(self) -> u64 {
        self.duration_tenths as u64 * 100
    }

    pub fn height(self) -> i32 {
        self.card_height
            .map(|height| height.max(self.min_height()))
            .unwrap_or(if self.single {
                design::SINGLE_HEIGHT
            } else {
                design::DOUBLE_HEIGHT
            })
    }

    pub fn min_height(self) -> i32 {
        if self.single {
            design::MIN_SINGLE_HEIGHT
        } else {
            design::MIN_DOUBLE_HEIGHT
        }
    }

    pub fn decode_height(value: u32) -> Option<i32> {
        (design::MIN_SINGLE_HEIGHT as u32..=design::MAX_HEIGHT as u32)
            .contains(&value)
            .then_some(value as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub fn px(dip: i32, dpi: u32) -> i32 {
    (dip * dpi as i32 + 48) / 96
}

pub fn placement(config: Config, work: Rect, dpi: u32, slot: usize) -> Placement {
    let margin = px(design::CARD_MARGIN, dpi);
    let width = px(config.width, dpi).min((work.right - work.left - 2 * margin).max(1));
    let height = px(config.height(), dpi);
    let offset = (height + px(design::CARD_GAP, dpi)) * slot as i32;
    let x = match config.anchor {
        Anchor::BottomLeft | Anchor::TopLeft => work.left + margin,
        Anchor::TopCenter => work.left + (work.right - work.left - width) / 2,
        _ => work.right - margin - width,
    };
    let y = if config.anchor.bottom() {
        work.bottom - margin - height - offset
    } else {
        work.top + margin + offset
    };
    Placement {
        x,
        y,
        width,
        height,
    }
}

pub fn custom_placement(
    config: Config,
    work: Rect,
    dpi: u32,
    slot: usize,
    point: Point,
) -> Placement {
    let width = px(config.width, dpi).min((work.right - work.left).max(1));
    let height = px(config.height(), dpi).min((work.bottom - work.top).max(1));
    let x = point
        .x
        .saturating_sub(width / 2)
        .clamp(work.left, (work.right - width).max(work.left));
    let bottom = (work.bottom - height).max(work.top);
    let base = point.y.saturating_sub(height / 2).clamp(work.top, bottom);
    let stride = height + px(design::CARD_GAP, dpi);
    let above = (base - work.top) / stride;
    let below = (bottom - base) / stride;
    let slot = slot as i32;
    let offset = if below >= above {
        if slot <= below {
            slot
        } else {
            below - slot
        }
    } else if slot <= above {
        -slot
    } else {
        slot - above
    };
    let y = (base + offset * stride).clamp(work.top, bottom);
    Placement {
        x,
        y,
        width,
        height,
    }
}

pub fn stack_slots(hovered: Option<(usize, usize)>) -> [usize; LIMIT] {
    let mut slots = std::array::from_fn(|index| index);
    if let Some((index, slot)) = hovered {
        if index < slot {
            slots[index..=slot].rotate_right(1);
        } else {
            slots[slot..=index].rotate_left(1);
        }
    }
    slots
}

#[derive(Clone, Copy, Debug)]
pub struct Lifetime {
    pub born: u64,
    deadline: u64,
    remaining: Option<u64>,
    exit: Option<(u64, u64)>,
}

impl Lifetime {
    pub fn new(now: u64, duration_ms: u64) -> Self {
        Self {
            born: now,
            deadline: now + duration_ms,
            remaining: None,
            exit: None,
        }
    }

    pub fn hover(&mut self, now: u64, inside: bool) {
        match (self.remaining, inside) {
            (None, true) => {
                let (fade_start, fade_duration) = self.exit.unwrap_or((self.deadline, FADE_MS));
                if now.saturating_sub(fade_start) < fade_duration {
                    self.remaining = Some(self.deadline.saturating_sub(now));
                    self.exit = None;
                }
            }
            (Some(remaining), false) => {
                self.deadline = now + remaining;
                self.remaining = None;
            }
            _ => {}
        }
    }

    pub fn is_hovered(self) -> bool {
        self.remaining.is_some()
    }

    pub fn is_exiting(self) -> bool {
        self.exit.is_some()
    }

    pub fn evict(&mut self, now: u64) {
        if !self.is_hovered() && !self.is_exiting() {
            self.exit = Some((now, OVERFLOW_MS));
        }
    }

    pub fn frame(&mut self, now: u64, motion: bool) -> Frame {
        if self.exit.is_none() && self.remaining.is_none() && now >= self.deadline {
            self.exit = Some((self.deadline, FADE_MS));
        }
        let enter = now.saturating_sub(self.born) as f32 / ENTER_MS as f32;
        let slide = if motion {
            (1.0 - enter.clamp(0.0, 1.0)).powi(3)
        } else {
            0.0
        };
        let fade = self.exit.map(|(start, duration)| {
            1.0 - (now.saturating_sub(start) as f32 / duration as f32).min(1.0)
        });
        let alpha = (255.0 * enter.clamp(0.0, 1.0) * fade.unwrap_or(1.0)).round() as u8;
        let next = if fade == Some(0.0) {
            None
        } else if enter < 1.0 || fade.is_some() {
            Some(now + 16)
        } else {
            self.remaining.is_none().then_some(self.deadline)
        };
        Frame {
            alpha,
            slide,
            next,
            done: fade == Some(0.0),
        }
    }

    pub fn can_click(self, now: u64) -> bool {
        self.exit.is_none() && now.saturating_sub(self.born) >= CLICK_GUARD_MS
    }
}

pub struct Frame {
    pub alpha: u8,
    pub slide: f32,
    pub next: Option<u64>,
    pub done: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_validate() {
        let defaults = Config::default();
        assert_eq!(
            (defaults.width, defaults.single, defaults.anchor),
            (276, true, Anchor::BottomRight)
        );
        for anchor in Anchor::ALL {
            let config = Config {
                width: 480,
                duration_tenths: 80,
                opacity: 40,
                single: true,
                anchor,
                ..defaults
            };
            assert_eq!(Config::decode(config.encode()), Some(config));
        }
        for theme in Theme::ALL {
            let config = Config { theme, ..defaults };
            assert_eq!(Config::decode(config.encode()), Some(config));
        }
        assert_eq!(Config::decode(defaults.encode() | (3 << 29)), None);
        assert_eq!(Config::decode(defaults.encode() | (1 << 31)), None);
        assert_eq!(Config::decode(0), None);
        assert_eq!(
            Config::decode(Config::default().encode() | (15 << 25)),
            None
        );
        let legacy = 312 | (4 << 10) | (94 << 14);
        assert_eq!(
            Config::decode(legacy),
            Some(Config {
                width: 312,
                single: false,
                ..Config::default()
            })
        );
        let fractional = Config {
            duration_tenths: 23,
            ..Config::default()
        };
        assert_eq!(Config::decode(fractional.encode()), Some(fractional));
        assert_eq!(
            Lifetime::new(100, fractional.duration_ms())
                .frame(400, true)
                .next,
            Some(2400)
        );
    }

    #[test]
    fn placement_respects_negative_monitor_coordinates_and_gravity() {
        let work = Rect {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let config = Config {
            width: 312,
            single: false,
            ..Config::default()
        };
        let base = placement(config, work, 144, 0);
        let second = placement(config, work, 144, 1);
        assert_eq!(
            (base.x, base.y, base.width, base.height),
            (-489, 944, 468, 75)
        );
        assert!(second.y < base.y);
        let top = Config {
            anchor: Anchor::TopCenter,
            single: true,
            ..config
        };
        assert_eq!(placement(top, work, 96, 0).x, -1116);
        assert!(placement(top, work, 96, 1).y > placement(top, work, 96, 0).y);
    }

    #[test]
    fn height_defaults_follow_layout_and_custom_height_preserves_width() {
        let automatic = Config::default();
        assert_eq!(automatic.height(), design::SINGLE_HEIGHT);
        assert_eq!(
            Config {
                single: false,
                ..automatic
            }
            .height(),
            design::DOUBLE_HEIGHT
        );
        let custom = Config {
            card_height: Config::decode_height(84),
            ..automatic
        };
        for single in [true, false] {
            let config = Config { single, ..custom };
            let work = Rect {
                left: 0,
                top: 0,
                right: 1000,
                bottom: 600,
            };
            let card = placement(config, work, 144, 0);
            let stacked = placement(config, work, 144, 1);
            assert_eq!(card.width, px(automatic.width, 144));
            assert_eq!(card.height, px(84, 144));
            assert_eq!(card.y - stacked.y, card.height + px(design::CARD_GAP, 144));
        }
        let compact = Config {
            card_height: Config::decode_height(30),
            ..automatic
        };
        assert_eq!(compact.height(), 30);
        assert_eq!(
            Config {
                single: false,
                ..compact
            }
            .height(),
            design::MIN_DOUBLE_HEIGHT
        );
        assert_eq!(compact.height(), 30);
        assert_eq!(Config::decode_height(0), None);
        assert_eq!(Config::decode_height(121), None);
    }

    #[test]
    fn custom_positions_fit_the_work_area_and_keep_the_selected_card_in_place() {
        let config = Config {
            anchor: Anchor::Custom,
            ..Config::default()
        };
        let work = Rect {
            left: -1920,
            top: -120,
            right: 0,
            bottom: 1000,
        };
        let middle = custom_placement(config, work, 144, 0, Point { x: -700, y: 400 });
        assert_eq!(
            (middle.x + middle.width / 2, middle.y + middle.height / 2),
            (-700, 400)
        );

        let bottom = Point { x: -1, y: 999 };
        let first = custom_placement(config, work, 144, 0, bottom);
        let next = custom_placement(config, work, 144, 1, bottom);
        assert_eq!((first.x + first.width, first.y + first.height), (0, 1000));
        assert!(next.y + next.height < first.y);

        let short = Rect {
            left: 0,
            top: 0,
            right: 300,
            bottom: 132,
        };
        let positions = [0, 1, 2]
            .map(|slot| custom_placement(config, short, 96, slot, Point { x: 150, y: 66 }).y);
        assert_eq!(positions, [49, 90, 8]);
    }

    #[test]
    fn hover_freezes_and_protects_against_eviction() {
        let mut life = Lifetime::new(100, 2000);
        assert!(!life.can_click(399));
        assert!(life.can_click(400));
        life.hover(1100, true);
        assert_eq!(life.frame(8000, true).next, None);
        life.hover(8000, false);
        assert_eq!(life.frame(8001, true).next, Some(9000));
        life.hover(8200, true);
        life.evict(8300);
        assert!(life.can_click(8300));
        assert_eq!(life.frame(12000, true).next, None);
        life.hover(12000, false);
        assert_eq!(life.frame(12001, true).next, Some(12800));
    }

    #[test]
    fn hover_can_save_a_card_during_fade_out() {
        let mut life = Lifetime::new(100, 2000);
        life.evict(500);
        assert!(life.is_exiting());
        life.hover(560, true);
        assert!(life.is_hovered());
        assert!(!life.is_exiting());
        assert_eq!(life.frame(7000, true).alpha, 255);

        life.hover(7000, false);
        assert!(life.frame(8720, true).done);
    }

    #[test]
    fn stack_slots_leave_hovered_card_in_its_previous_slot() {
        assert_eq!(stack_slots(None), [0, 1, 2]);
        assert_eq!(stack_slots(Some((1, 0))), [1, 0, 2]);
        assert_eq!(stack_slots(Some((2, 0))), [1, 2, 0]);
        assert_eq!(stack_slots(Some((0, 2))), [2, 0, 1]);
        assert_eq!(stack_slots(Some((1, 1))), [0, 1, 2]);
    }

    #[test]
    fn animation_releases_its_timer_after_settling() {
        let mut life = Lifetime::new(1, 3000);
        assert!(life.frame(1, true).slide > 0.0);
        assert_eq!(life.frame(1, false).slide, 0.0);
        assert_eq!(life.frame(161, true).next, Some(3001));
        assert_eq!(life.frame(3091, true).alpha, 128);
        assert!(life.frame(3181, true).done);
    }
}
