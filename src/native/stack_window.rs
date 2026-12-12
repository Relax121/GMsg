use super::*;
use crate::core::stack::{self, EXIT};

// Hover pauses presentation, not reception. Bound the in-memory backlog separately.
const PENDING_LIMIT: usize = 32;

impl App {
    pub(super) fn push(&mut self, notice: Notice) {
        self.preview = None;
        self.preview_end = None;
        if self.pending.len() >= PENDING_LIMIT {
            self.pending.pop_front();
        }
        self.pending.push_back(notice);
        self.refresh();
    }

    fn archive(&mut self, card: Card) {
        if !card.notice.is_live() {
            return;
        }
        self.remember(&card.notice, card.arrivals);
    }

    pub(super) fn remember(&mut self, notice: &Notice, arrivals: u16) {
        let hide = self.card_options.hide_body
            || rules::find(&self.rules, notice.rule_sender()).is_some_and(|r| r.hide_body);
        self.recent_sequence = self.recent_sequence.wrapping_add(1);
        let mut item = Recent::from_notice(self.recent_sequence, notice, hide);
        if !hide && arrivals > 1 {
            let summary = design::group_summary(arrivals, self.language);
            item.body = if notice.title.is_empty() {
                summary
            } else {
                format!("{} · {summary}", notice.title)
            };
        }
        self.recent.truncate(RECENT_LIMIT - 1);
        self.recent.push_front(item);
    }

    fn consume(&mut self, mut notice: Notice, now: u64) {
        let sample = !notice.is_live();
        if !sample {
            for slot in &mut self.cards {
                if slot.as_ref().is_some_and(|c| !c.notice.is_live()) {
                    *slot = None;
                }
            }
            self.compact();
        }
        let limit = self.card_options.limit;
        let candidate = self.cards.iter().position(|slot| {
            slot.as_ref().is_some_and(|card| {
                if sample {
                    !card.notice.is_live()
                        && card.notice.app == notice.app
                        && card.notice.title == notice.title
                } else {
                    now.saturating_sub(card.latest_arrival) <= 1000
                        && card.notice.can_group_with(&notice)
                }
            })
        });
        if let Some(i) = candidate {
            self.cards[..=i].rotate_right(1);
            self.reorder = true;
            let card = self.cards[0].as_mut().unwrap();
            if card.filler {
                card.filler = false;
            } else {
                if let Some(id) = card.notice.event_fingerprint() {
                    card.merged_events.rotate_right(1);
                    card.merged_events[0] = id;
                }
                card.arrivals = card.arrivals.saturating_add(1);
                if !self.card_options.hide_body
                    && !rules::find(&self.rules, notice.rule_sender()).is_some_and(|r| r.hide_body)
                {
                    if card.history.len() == 2 {
                        card.history.pop_front();
                    }
                    card.history
                        .push_back(std::mem::take(&mut card.notice.body));
                }
            }
            std::mem::swap(&mut notice.icon, &mut card.notice.icon);
            card.notice = notice;
            card.expanded_text = None;
            card.surface = None;
            card.measured = None;
            card.born = now;
            card.latest_arrival = now;
            card.left_down = false;
        } else {
            if let Some(card) = self.cards[limit - 1].take() {
                self.archive(card);
            }
            self.insert(notice, now);
        }
        self.clock.restart(now, self.config.duration_ms());
    }

    pub(super) fn fill_samples(&mut self, now: u64) {
        if self.cards[0].as_ref().is_none_or(|c| c.notice.is_live()) {
            return;
        }
        for index in 0..4 {
            let Some(i) = self.cards[..self.card_options.limit]
                .iter()
                .position(Option::is_none)
            else {
                break;
            };
            let demo = Notice::sample(index, self.language);
            if self
                .cards
                .iter()
                .flatten()
                .any(|card| card.notice.app == demo.app)
            {
                continue;
            }
            if let Ok(mut card) = Card::new(self.hwnd, demo, now, false) {
                card.filler = true;
                self.cards[i] = Some(card);
                self.reorder = true;
            }
        }
    }

    pub(super) fn card_input(&mut self, hwnd: HWND, event: isize) {
        let now = tick();
        if event == 4 {
            self.open_card_menu(hwnd);
            return;
        }
        if self.clock.exit.is_none() {
            for (i, slot) in self.cards.iter_mut().enumerate() {
                let Some(card) = slot.as_mut().filter(|c| c.hwnd == hwnd) else {
                    continue;
                };
                if i > 0 && !self.clock.expanded {
                    break;
                }
                let allowed = now.saturating_sub(card.born) >= core::CLICK_GUARD_MS;
                match event {
                    5 => card.left_down = allowed,
                    3 | 6 if std::mem::take(&mut card.left_down) && allowed => {
                        if event == 6 || !card.notice.is_live() {
                            *slot = None;
                        } else if let Some(target) = card.notice.destination() {
                            self.navigation.open(
                                self.hwnd,
                                target,
                                notification_center::Origin::Card(hwnd, card.born),
                            );
                        }
                    }
                    _ => {}
                }
                break;
            }
        }
        self.refresh();
    }

    fn inside(&mut self) -> (bool, bool) {
        if !self.menu_card.is_invalid() {
            return (true, false);
        }
        if self.tray_open && self.config.anchor == Anchor::BottomRight {
            return (false, false);
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return (false, false);
        }
        let hit = unsafe { WindowFromPoint(point) };
        self.hovered = HWND::default();
        let mut above = false;
        let mut below = false;
        for card in self.cards.iter_mut().flatten() {
            if hit == card.hwnd {
                self.hovered = hit;
                unsafe {
                    track_hover(hit);
                }
            } else {
                card.left_down = false;
            }
            if self.clock.expanded {
                let mut bounds = RECT::default();
                if unsafe { GetWindowRect(card.hwnd, &mut bounds) }.is_ok()
                    && point.x >= bounds.left
                    && point.x < bounds.right
                {
                    above |= bounds.bottom <= point.y;
                    below |= bounds.top > point.y;
                }
            }
        }
        // A transparent gap passes clicks through. Recheck only while the pointer is in it.
        let gap = self.hovered.is_invalid() && above && below;
        (!self.hovered.is_invalid() || gap, gap)
    }

    pub(super) fn suppress_existing(&mut self) {
        if (self.cards.iter().flatten().any(|c| c.notice.is_live())
            || self.pending.iter().any(Notice::is_live))
            && quiet()
        {
            self.pending.retain(|n| !n.is_live());
            for card in &mut self.cards {
                if card.as_ref().is_some_and(|c| c.notice.is_live()) {
                    *card = None;
                }
            }
        }
        self.refresh();
    }

    pub(super) fn refresh(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER);
        }
        self.compact();
        if self.cards[0].is_none() && self.pending.is_empty() && self.preview.is_none() {
            self.release();
            return;
        }
        if self.paused || dnd::active() {
            self.clear();
            return;
        }
        let now = tick();
        if self.preview_end.is_some_and(|end| now >= end) {
            self.preview = None;
            self.preview_end = None;
        }
        if !self.menu_card.is_invalid()
            && !self
                .cards
                .iter()
                .flatten()
                .any(|c| c.hwnd == self.menu_card)
        {
            self.close_card_menu();
        }
        let before = self.recent_sequence;
        let mut next = None;
        if self.cards[0].is_some() {
            let (inside, gap) = self.inside();
            if gap {
                next = Some(now + 100);
            }
            self.clock.update(now, inside, self.motion);
            if self.clock.exit.is_some_and(|start| {
                !self.motion || now >= start + EXIT || !self.pending.is_empty()
            }) {
                for index in (0..LIMIT).rev() {
                    if let Some(card) = self.cards[index].take() {
                        self.archive(card);
                    }
                }
            }
        }
        if self.cards[0].is_none() {
            self.clock = Default::default();
            self.hovered = HWND::default();
        }
        if !self.clock.held && self.clock.exit.is_none() {
            for i in (self.card_options.limit..LIMIT).rev() {
                if let Some(card) = self.cards[i].take() {
                    self.archive(card);
                }
            }
            let fill = self.pending.back().is_some_and(|notice| !notice.is_live());
            while let Some(notice) = self.pending.pop_front() {
                self.consume(notice, now);
            }
            if fill {
                self.fill_samples(now);
            }
        }
        if before != self.recent_sequence {
            self.update_tray_tip();
        }
        if self.cards[0].is_none() && self.preview.is_none() {
            self.release();
            return;
        }
        if self.area.is_none() {
            self.area = monitor_area(notification_monitor(self.display));
        }
        if self.canvas.is_none() {
            self.canvas = render::Canvas::new().ok();
        }
        let (Some((work, dpi)), Some(canvas)) = (self.area, self.canvas.as_ref()) else {
            self.clear();
            return;
        };
        let config = self.config;
        let custom = self
            .custom_offset
            .filter(|_| config.anchor == Anchor::Custom)
            .map(|offset| point_with_offset(work, offset));
        let mut front = match custom {
            Some(point) => core::custom_placement(config, work, dpi, 0, point),
            None => core::placement(config, work, dpi, 0),
        };
        let up = custom.map_or(config.anchor.bottom(), |_| {
            front.y - work.top > work.bottom - front.y - front.height
        });
        let style = render::CardStyle::new(config, self.light);
        let accent = design::palette(self.light).blue;
        let hidden = design::HIDDEN_BODY.get(self.language);
        if let Some(card) = self.preview.as_mut() {
            let mut alpha = self.preview_end.map_or(255, |end| {
                if self.motion && now + EXIT >= end {
                    earlier(&mut next, Some(now + 16));
                    ((end - now) * 255 / EXIT) as u8
                } else {
                    earlier(&mut next, Some(if self.motion { end - EXIT } else { end }));
                    255
                }
            });
            if self.tray_open && config.anchor == Anchor::BottomRight {
                alpha = 0;
            }
            if card
                .present(
                    canvas,
                    front,
                    dpi,
                    style.with_state(self.card_options.hide_body.then_some(hidden), false),
                    alpha,
                    0,
                    accent,
                    false,
                )
                .is_err()
            {
                self.clear();
                return;
            }
        } else {
            let bar_ms = if self.motion && !(self.tray_open && config.anchor == Anchor::BottomRight)
            {
                config.duration_ms().min(2000)
            } else {
                0
            };
            earlier(&mut next, self.clock.next(now, bar_ms));
            let fade = self
                .clock
                .exit
                .map_or(1.0, |start| 1.0 - (now - start) as f32 / EXIT as f32);
            let mut height_sum = 0;
            let mut heights = [0; LIMIT];
            let mut styles = [style; LIMIT];
            let gap = px(design::CARD_GAP, dpi);
            for (i, card) in self.cards.iter_mut().flatten().enumerate() {
                let hide = self.card_options.hide_body
                    || rules::find(&self.rules, card.notice.rule_sender())
                        .is_some_and(|r| r.hide_body);
                if !self.clock.expanded {
                    card.expanded_text = None;
                }
                if hide {
                    card.history.clear();
                    card.expanded_text = None;
                } else if self.clock.expanded
                    && !card.history.is_empty()
                    && card.expanded_text.is_none()
                {
                    let mut body = String::new();
                    for line in &card.history {
                        body.push_str(line);
                        body.push('\n');
                    }
                    body.push_str(&card.notice.body);
                    card.expanded_text = Some(body);
                }
                let pinned = self.hovered == card.hwnd && (i == 0 || self.clock.expanded);
                styles[i] = style
                    .with_state(hide.then_some(hidden), pinned)
                    .with_group(card.arrivals, self.language)
                    .expanded(self.clock.expanded);
                heights[i] = card.height(canvas, front.width, dpi, styles[i]);
                height_sum += heights[i] + if i > 0 { gap } else { 0 };
            }
            if up {
                front.y += front.height - heights[0];
            }
            front.height = heights[0];
            if self.clock.expanded {
                if up {
                    front.y = front.y.max(work.top + height_sum - front.height);
                } else {
                    front.y = front.y.min(work.bottom - height_sum);
                }
            }
            let mut offset = 0;
            let mut previous = HWND_TOPMOST;
            for (i, card) in self.cards.iter_mut().flatten().enumerate() {
                let amount = self.clock.spread.fraction(now, i);
                let folded = i > 0 && amount == 0.0;
                let mut place = stack::layer(front, heights[i], i, offset, up, amount, dpi, work);
                offset += heights[i] + gap;
                let mut style = styles[i];
                if folded {
                    let edge = px(7, dpi);
                    place.height = edge;
                    place.y = if up {
                        front.y - edge * i as i32
                    } else {
                        front.y + front.height + edge * (i as i32 - 1)
                    };
                    style = style.edge(i, up);
                } else if i > 0 {
                    // Keep fixed texture dimensions throughout translation.
                    place.x = front.x;
                    place.width = front.width;
                }
                let p = if i == 0 && self.motion && !card.filler {
                    stack::ease(now.saturating_sub(card.born) as f32 / core::ENTER_MS as f32)
                } else {
                    1.0
                };
                if p < 1.0 {
                    earlier(&mut next, Some(now + 16));
                }
                place.y += ((1.0 - p) * px(8, dpi) as f32).round() as i32 * if up { 1 } else { -1 };
                let opacity = if folded {
                    if i == 1 {
                        0.85
                    } else {
                        0.65
                    }
                } else if i > 0 {
                    amount
                } else {
                    p
                };
                let alpha = if self.tray_open && config.anchor == Anchor::BottomRight {
                    0
                } else {
                    (255.0 * opacity * fade).round() as u8
                };
                let progress = if i == 0 && bar_ms > 0 && self.clock.left() <= bar_ms {
                    ((place.width - 2 * px(10, dpi)).max(0) as u64 * self.clock.left() / bar_ms)
                        as i32
                } else {
                    0
                };
                if card
                    .present(
                        canvas,
                        place,
                        dpi,
                        style,
                        alpha,
                        progress,
                        accent,
                        self.clock.expanded,
                    )
                    .is_err()
                {
                    self.clear();
                    return;
                }
                if self.reorder {
                    unsafe {
                        let _ = SetWindowPos(
                            card.hwnd,
                            previous,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE,
                        );
                    }
                    previous = card.hwnd;
                }
            }
            self.reorder = false;
        }
        self.watch_foreground(self.cards.iter().flatten().any(|c| c.notice.is_live()));
        self.start_icon_lookup();
        if let Some(deadline) = next {
            let delay = deadline.saturating_sub(tick()).clamp(10, u32::MAX as u64) as u32;
            unsafe {
                SetTimer(self.hwnd, TIMER, delay, None);
            }
        }
    }
}
