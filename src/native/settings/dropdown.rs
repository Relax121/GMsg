//! Settings menus share a short-lived, owner-drawn Win32 menu. Keep the
//! combo boxes as the source of selection, keyboard and accessibility data.
use super::*;

pub(super) struct Menu {
    button: HWND,
    choice: bool,
    width: u32,
    items: Vec<(usize, String)>,
    checked: Option<usize>,
}

// Reserve the same chevron space in the field, popup and accessible native list.
pub(super) fn label_area(mut bounds: RECT, dpi: u32) -> RECT {
    bounds.left += px(10, dpi);
    bounds.right -= px(30, dpi);
    bounds
}

impl Panel {
    pub(super) fn menu_open(&self, button: HWND) -> bool {
        self.dropdown
            .borrow()
            .as_ref()
            .is_some_and(|menu| menu.button == button)
    }

    pub(super) unsafe fn measure_menu(&self, item: &mut MEASUREITEMSTRUCT) -> bool {
        let menu = self.dropdown.borrow();
        let Some(menu) = menu.as_ref() else {
            return false;
        };
        item.itemWidth = menu.width;
        item.itemHeight = px(32, self.dpi.get()) as u32;
        true
    }

    pub(super) unsafe fn draw_menu(&self, item: &DRAWITEMSTRUCT) {
        let menu = self.dropdown.borrow();
        let Some(menu) = menu.as_ref() else { return };
        let index = item.itemID.wrapping_sub(1) as usize;
        let Some((_, label)) = menu.items.get(index) else {
            return;
        };
        let colors = self.colors();
        let hot = item.itemState.0 & ODS_SELECTED.0 != 0;
        let current = menu.checked == Some(index);
        let dpi = self.dpi.get();
        let dc = item.hDC;
        let area = item.rcItem;
        let saved = SaveDC(dc);
        fill(
            dc,
            area,
            0,
            if hot || current {
                colors.selection
            } else {
                colors.list
            },
        );
        let (area, alignment) = if menu.choice {
            (label_area(area, dpi), DT_CENTER)
        } else {
            let mut area = area;
            area.left += px(22, dpi);
            area.right -= px(8, dpi);
            (area, DT_LEFT)
        };
        text(
            dc,
            self.fonts.get()[4],
            label,
            area,
            if current {
                colors.blue
            } else {
                colors.control_text
            },
            alignment | DT_END_ELLIPSIS,
        );
        let _ = RestoreDC(dc, saved);
    }

    pub(super) unsafe fn track_menu(
        &self,
        window: HWND,
        button: HWND,
        items: Vec<(usize, String)>,
        checked: Option<usize>,
    ) -> Option<usize> {
        if items.is_empty() || self.dropdown.borrow().is_some() {
            return None;
        }
        let mut bounds = RECT::default();
        GetWindowRect(button, &mut bounds).ok()?;
        let dpi = self.dpi.get();
        let choice = matches!(GetDlgCtrlID(button) as u16, POSITION | DISPLAY);
        let width = bounds.right - bounds.left;
        let (width, x, align) = if choice {
            (width, bounds.left + width / 2, TPM_CENTERALIGN)
        } else {
            (width.max(px(186, dpi)), bounds.left, TPM_LEFTALIGN)
        };
        let menu = CreatePopupMenu().ok()?;
        if choice {
            let style = MENUINFO {
                cbSize: size_of::<MENUINFO>() as u32,
                fMask: MIM_STYLE,
                dwStyle: MNS_NOCHECK,
                ..Default::default()
            };
            let _ = SetMenuInfo(menu, &style);
        }
        for (i, (_, label)) in items.iter().enumerate() {
            // Keep a native string for accessibility while painting with GMsg's palette.
            let info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE,
                fType: MFT_OWNERDRAW,
                ..Default::default()
            };
            let flags = if checked == Some(i) {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            if AppendMenuW(menu, MF_STRING | flags, i + 1, PCWSTR(wide(label).as_ptr())).is_err()
                || SetMenuItemInfoW(menu, i as u32, true, &info).is_err()
            {
                let _ = DestroyMenu(menu);
                return None;
            }
        }
        self.dropdown.replace(Some(Menu {
            button,
            choice,
            width: width as u32,
            items,
            checked,
        }));
        // Paint just the trigger before entering the menu loop. Do not block
        // on the system slide animation or change system-wide preferences.
        scene::refresh(button);
        let placement = TPMPARAMS {
            cbSize: size_of::<TPMPARAMS>() as u32,
            rcExclude: bounds,
        };
        let flags = TPM_RETURNCMD | TPM_NOANIMATION | TPM_WORKAREA | TPM_VERTICAL | align;
        let owner = self as *const Panel as isize;
        let command = TrackPopupMenuEx(
            menu,
            flags.0,
            x,
            bounds.bottom + px(4, dpi),
            window,
            Some(&placement),
        )
        .0;
        let _ = DestroyMenu(menu);
        // Processing menu messages may have closed the window or replaced the page.
        if GetWindowLongPtrW(window, GWLP_USERDATA) != owner {
            return None;
        }
        let state = self.dropdown.take()?;
        if !IsWindow(button).as_bool() {
            return None;
        }
        if state.choice && command == 0 {
            consume_dismiss_press(button);
            scene::refresh(button);
            return None;
        }
        // Coalesce the arrow and new selection into one paint.
        scene::invalidate(button);
        let index = usize::try_from(command).ok()?.checked_sub(1)?;
        state.items.get(index).map(|(action, _)| *action)
    }
}

// A click outside TrackPopupMenuEx can be queued again for the window below.
// Consume only the press on this trigger, never an outside click or a later release.
unsafe fn consume_dismiss_press(button: HWND) {
    let mut next = MSG::default();
    let pending = PeekMessageW(
        &mut next,
        HWND::default(),
        WM_LBUTTONDOWN,
        WM_LBUTTONDBLCLK,
        PM_NOREMOVE | PM_NOYIELD,
    );
    if pending.as_bool()
        && next.hwnd == button
        && matches!(next.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)
    {
        let press = next.message;
        let _ = PeekMessageW(&mut next, button, press, press, PM_REMOVE | PM_NOYIELD);
    }
}

pub(super) unsafe fn is_open(combo: HWND) -> bool {
    let panel = GetParent(combo)
        .and_then(|host| GetParent(host))
        .ok()
        .and_then(|window| (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Panel).as_ref());
    panel.is_some_and(|panel| panel.menu_open(combo))
        || SendMessageW(combo, CB_GETDROPPEDSTATE, WPARAM(0), LPARAM(0)).0 != 0
}

pub(super) unsafe fn toggle_choice(combo: HWND, id: u16) {
    let Ok(host) = GetParent(combo) else { return };
    let Ok(window) = GetParent(host) else { return };
    let Some(panel) = (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Panel).as_ref() else {
        return;
    };
    if panel.menu_open(combo) {
        let _ = EndMenu();
        return;
    }
    if SendMessageW(combo, CB_GETDROPPEDSTATE, WPARAM(0), LPARAM(0)).0 != 0 {
        SendMessageW(combo, CB_SHOWDROPDOWN, WPARAM(0), LPARAM(0));
        return;
    }
    let _ = SetFocus(combo);
    let current = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
    // Reuse the display identities already populated by the page. Opening
    // this menu must not enumerate monitors or rebuild the combo contents.
    let items = if id == DISPLAY {
        let count = SendMessageW(combo, CB_GETCOUNT, WPARAM(0), LPARAM(0)).0;
        (0..count)
            .filter_map(|index| {
                let data = SendMessageW(combo, CB_GETITEMDATA, WPARAM(index as usize), LPARAM(0)).0;
                (data > 0).then(|| (data as usize, panel.display_label(data as u32)))
            })
            .collect()
    } else {
        options(id)
            .iter()
            .enumerate()
            .map(|(index, &label)| (index, panel.label(label).to_owned()))
            .collect()
    };
    let Some(value) = panel.track_menu(window, combo, items, usize::try_from(current).ok()) else {
        return;
    };
    // Display topology may have changed while the menu was up.
    let index = if id == DISPLAY {
        let count = SendMessageW(combo, CB_GETCOUNT, WPARAM(0), LPARAM(0)).0;
        let Some(index) = (0..count).find(|i| {
            SendMessageW(combo, CB_GETITEMDATA, WPARAM(*i as usize), LPARAM(0)).0 as usize == value
        }) else {
            return;
        };
        index as usize
    } else {
        value
    };
    let selected = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
    if index as isize == selected && !(id == POSITION && index == Anchor::Custom as usize) {
        return;
    }
    if SendMessageW(combo, CB_SETCURSEL, WPARAM(index), LPARAM(0)).0 < 0 {
        return;
    }
    SendMessageW(
        host,
        WM_COMMAND,
        WPARAM(id as usize | ((CBN_SELCHANGE as usize) << 16)),
        LPARAM(combo.0 as isize),
    );
}
