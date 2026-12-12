//! Switch the native controls once. Only the small selection indicator and
//! its ink change on subsequent frames, sampled from the same clock.
use super::*;

pub(super) const WARM_TIMER: usize = 7;
const PARKED: i32 = 200;

#[derive(Clone, Copy)]
pub(super) struct PageMotion {
    started: Option<u64>,
    from: [f32; 3],
}

impl Panel {
    pub(super) unsafe fn request_motion(&self, hwnd: HWND) -> bool {
        // Calling SetTimer again resets the deadline, starving frames on hover.
        if !self.motion_timer.get() {
            self.motion_timer
                .set(SetTimer(hwnd, MOTION_TIMER, USER_TIMER_MINIMUM, None) != 0);
        }
        self.motion_timer.get()
    }

    fn hovered_page(&self, target: HoverTarget) -> Option<Page> {
        let HoverTarget::Button(id) = target else {
            return None;
        };
        TABS.iter()
            .position(|&tab| tab == id)
            .map(|i| Page::ALL[i])
            .filter(|&page| page != self.page.get())
    }

    pub(super) unsafe fn schedule_warmup(&self, hwnd: HWND, target: HoverTarget) {
        let _ = KillTimer(hwnd, WARM_TIMER);
        if let Some(page) = self.hovered_page(target) {
            if self.cached_page(hwnd, page).is_none() {
                SetTimer(hwnd, WARM_TIMER, 80, None);
            }
        }
    }

    // Prepare only the page the pointer lingers on. A zero-sized parked host
    // still needs its first layout when selected.
    pub(super) unsafe fn warm_page(&self, hwnd: HWND) {
        let _ = KillTimer(hwnd, WARM_TIMER);
        let Some(page) = self.hovered_page(self.hover.get().target) else {
            return;
        };
        if self.cached_page(hwnd, page).is_none() && IsWindowVisible(hwnd).as_bool() {
            if let Ok(host) = self.create_page(hwnd, page) {
                self.park_page(host, page);
            }
        }
    }

    pub(super) unsafe fn cached_page(&self, hwnd: HWND, page: Page) -> Option<HWND> {
        GetDlgItem(hwnd, PARKED + page as i32).ok()
    }

    pub(super) unsafe fn park_page(&self, host: HWND, page: Page) {
        // Only PAGE_HOST participates in control lookup. The parent owns all
        // HWNDs, including parked children if the settings window closes.
        SetWindowLongPtrW(host, GWLP_ID, (PARKED + page as i32) as isize);
    }

    pub(super) unsafe fn release_pages(&self, hwnd: HWND) {
        for page in Page::ALL {
            if let Some(host) = self.cached_page(hwnd, page) {
                let _ = DestroyWindow(host);
            }
        }
        if self.page.get() != Page::Appearance {
            self.preview_cache.borrow_mut().take();
        }
    }

    pub(super) unsafe fn present_page(&self, hwnd: HWND) {
        let _ = RedrawWindow(
            hwnd,
            None,
            None,
            RDW_INVALIDATE | RDW_NOERASE | RDW_NOCHILDREN,
        );
        if !self.controller.is_invalid()
            && IsWindowVisible(hwnd).as_bool()
            && self.drag_layer.borrow().is_none()
            && super::super::animations_enabled()
        {
            self.motion.set(Some(PageMotion {
                started: None,
                from: self.navigation.active.get(),
            }));
        } else {
            self.finish_motion();
        }
    }

    // The first render can initialize the preview. Only count time after
    // the new page and the starting selection have actually been submitted.
    pub(super) unsafe fn frame_presented(&self, hwnd: HWND) {
        if let Some(mut motion) = self.motion.get() {
            if motion.started.is_none() {
                motion.started = Some(super::super::tick());
                self.motion.set(Some(motion));
                if !self.request_motion(hwnd) {
                    self.settle_page(hwnd);
                }
            }
        }
    }

    pub(super) unsafe fn advance_page(&self, hwnd: HWND, now: u64) {
        let Some(motion) = self.motion.get() else {
            return;
        };
        let Some(started) = motion.started else {
            return;
        };
        let t = now.saturating_sub(started) as f32 / design::PAGE_ANIMATION_MS as f32;
        if t >= 1.0 {
            self.finish_motion();
        } else {
            let progress = navigation::selection_ease(t);
            let target = self.page.get() as usize;
            self.navigation.active.set(std::array::from_fn(|i| {
                let end = if i == target { 1.0 } else { 0.0 };
                motion.from[i] + (end - motion.from[i]) * progress
            }));
        }
        self.invalidate_tabs(hwnd);
    }

    pub(super) unsafe fn settle_page(&self, hwnd: HWND) {
        if self.motion.get().is_some() {
            self.finish_motion();
            self.invalidate_tabs(hwnd);
        }
    }
}
