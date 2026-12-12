//! Group time advances only while the user isn't reading the notification stack.
use super::{px, Placement, Rect};

const OPEN: u64 = 180;
const CLOSE: u64 = 300;
const MIN_READ: u64 = 1500;
const BUDGET: u64 = 20_000;
pub const EXIT: u64 = 160;

pub fn ease(progress: f32) -> f32 {
    if !(0.0..1.0).contains(&progress) || progress == 0.0 {
        return progress.clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..10 {
        let t = (lo + hi) * 0.5;
        if t * (0.6 + t * (-0.45 + t * 0.85)) < progress {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = (lo + hi) * 0.5;
    t * (2.55 + t * (-2.1 + 0.55 * t))
}

#[derive(Clone, Copy, Default)]
pub struct Spread {
    from: f32,
    started: u64,
    expanded: bool,
}

impl Spread {
    pub fn fraction(self, now: u64, depth: usize) -> f32 {
        let delay = if self.expanded && depth == 2 { 24 } else { 0 };
        let duration = if self.expanded { 220.0 } else { 180.0 };
        let p = ease(now.saturating_sub(self.started + delay) as f32 / duration);
        self.from + (u8::from(self.expanded) as f32 - self.from) * p
    }

    pub fn set(&mut self, now: u64, expanded: bool, motion: bool) {
        if self.expanded != expanded {
            self.from = self.fraction(now, 1);
            self.expanded = expanded;
            self.started = now;
        }
        if !motion {
            self.from = u8::from(expanded) as f32;
        }
    }

    pub fn moving(self, now: u64) -> bool {
        self.fraction(now, 2) != u8::from(self.expanded) as f32
    }
}

#[derive(Default)]
pub struct Clock {
    remaining: u64,
    budget: u64,
    last: Option<u64>,
    open_at: Option<u64>,
    close_at: Option<u64>,
    pub held: bool,
    pub expanded: bool,
    pub spread: Spread,
    pub exit: Option<u64>,
}

impl Clock {
    fn advance(&mut self, now: u64) {
        if let Some(last) = self.last.replace(now) {
            if !self.held {
                let elapsed = now.saturating_sub(last);
                self.remaining = self.remaining.saturating_sub(elapsed);
                self.budget = self.budget.saturating_sub(elapsed);
            }
        } else {
            self.budget = BUDGET;
        }
    }

    pub fn restart(&mut self, now: u64, duration: u64) {
        if self.exit.is_some() {
            *self = Self::default();
        }
        self.advance(now);
        self.remaining = duration;
    }

    pub fn update(&mut self, now: u64, inside: bool, motion: bool) {
        self.advance(now);
        if self.exit.is_some() {
            return;
        }
        if inside {
            self.close_at = None;
            if !self.held {
                self.held = true;
                self.open_at = Some(now + OPEN);
            }
            if self.open_at.is_some_and(|time| now >= time) {
                self.open_at = None;
                self.expanded = true;
            }
        } else if self.held {
            self.open_at = None;
            let delay = if self.expanded { CLOSE } else { 0 };
            if now >= *self.close_at.get_or_insert(now + delay) {
                if self.expanded {
                    self.remaining = self.remaining.max(MIN_READ);
                }
                self.held = false;
                self.expanded = false;
                self.close_at = None;
            }
        }
        self.spread.set(now, self.expanded, motion);
        if !self.held && self.left() == 0 {
            self.exit = Some(now);
        }
    }

    pub fn left(&self) -> u64 {
        self.remaining.min(self.budget)
    }

    pub fn next(&self, now: u64, bar_ms: u64) -> Option<u64> {
        if self.exit.is_some() || self.spread.moving(now) {
            return Some(now + 16);
        }
        if self.held {
            return self.open_at.or(self.close_at);
        }
        let left = self.left();
        Some(
            now + if left > bar_ms {
                left - bar_ms
            } else {
                left.min(33)
            },
        )
    }
}

/// The first card keeps its anchored edge. Subsequent offsets use measured heights.
pub fn layer(
    front: Placement,
    height: i32,
    depth: usize,
    offset: i32,
    up: bool,
    amount: f32,
    dpi: u32,
    work: Rect,
) -> Placement {
    let inset = (px(8 * depth as i32, dpi) as f32 * (1.0 - amount)).round() as i32;
    let folded = px(7 * depth as i32, dpi);
    let travel = folded + ((offset - folded) as f32 * amount).round() as i32;
    let y = if up {
        front.y + front.height - height - travel
    } else {
        front.y + travel
    };
    Placement {
        x: front.x + inset,
        y: y.clamp(work.top, (work.bottom - height).max(work.top)),
        width: (front.width - inset * 2).max(1),
        height,
    }
}
