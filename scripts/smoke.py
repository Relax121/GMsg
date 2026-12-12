"""Exercise the portable build in a Windows desktop session using synthetic cards."""
import ctypes as ct
import ctypes.wintypes as wt
import json
import platform
import subprocess
import sys
import time
from pathlib import Path


USER = ct.WinDLL("user32", use_last_error=True)
KERNEL = ct.WinDLL("kernel32", use_last_error=True)
PSAPI = ct.WinDLL("psapi", use_last_error=True)
CONTROLLER = "GMsg.Controller.1"
PANEL = "GMsg.Settings"
CARD = "GMsg.Card"
PAGE_HOST = 140
WNDENUMPROC = ct.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


def bind(dll, name, result, *args):
    method = getattr(dll, name)
    method.restype = result
    method.argtypes = args
    return method


enum_windows = bind(USER, "EnumWindows", wt.BOOL, WNDENUMPROC, wt.LPARAM)
get_class = bind(USER, "GetClassNameW", ct.c_int, wt.HWND, wt.LPWSTR, ct.c_int)
get_pid = bind(USER, "GetWindowThreadProcessId", wt.DWORD, wt.HWND, ct.POINTER(wt.DWORD))
get_style = bind(USER, "GetWindowLongPtrW", ct.c_ssize_t, wt.HWND, ct.c_int)
get_class_property = bind(USER, "GetClassLongPtrW", ct.c_size_t, wt.HWND, ct.c_int)
is_visible = bind(USER, "IsWindowVisible", wt.BOOL, wt.HWND)
get_rect = bind(USER, "GetWindowRect", wt.BOOL, wt.HWND, ct.POINTER(wt.RECT))
get_item = bind(USER, "GetDlgItem", wt.HWND, wt.HWND, ct.c_int)
foreground = bind(USER, "GetForegroundWindow", wt.HWND)
post = bind(USER, "PostMessageW", wt.BOOL, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
send_wait = bind(USER, "SendMessageTimeoutW", ct.c_ssize_t, wt.HWND, wt.UINT, wt.WPARAM,
                 wt.LPARAM, wt.UINT, wt.UINT, ct.POINTER(ct.c_size_t))


class Counters(ct.Structure):
    _fields_ = [("cb", wt.DWORD), ("faults", wt.DWORD)] + [
        (field, ct.c_size_t) for field in (
            "peak_ws", "ws", "peak_paged_pool", "paged_pool", "peak_nonpaged_pool",
            "nonpaged_pool", "pagefile", "peak_pagefile", "private",
        )
    ]


get_memory = bind(PSAPI, "GetProcessMemoryInfo", wt.BOOL, wt.HANDLE,
                  ct.POINTER(Counters), wt.DWORD)
get_process_times = bind(KERNEL, "GetProcessTimes", wt.BOOL, wt.HANDLE,
                         *[ct.POINTER(wt.FILETIME)] * 4)


def get_control(panel, control_id):
    page = get_item(panel, PAGE_HOST)
    return get_item(panel, control_id) or (get_item(page, control_id) if page else None)


def windows(process_id, class_name, *, visible=False):
    matches = []

    @WNDENUMPROC
    def callback(hwnd, _):
        pid = wt.DWORD()
        get_pid(hwnd, ct.byref(pid))
        if pid.value == process_id and (not visible or is_visible(hwnd)):
            buffer = ct.create_unicode_buffer(80)
            get_class(hwnd, buffer, len(buffer))
            if buffer.value == class_name:
                matches.append(hwnd)
        return 1

    enum_windows(callback, 0)
    return matches


def wait_for(predicate, description, seconds=10):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = predicate()
        if result:
            return result
        time.sleep(0.01)
    raise AssertionError(f"Timed out waiting for {description}")


def memory(process):
    info = Counters()
    info.cb = ct.sizeof(info)
    if not get_memory(int(process._handle), ct.byref(info), info.cb):
        raise ct.WinError(ct.get_last_error())
    return {"working_set_mib": round(info.ws / 2**20, 2), "private_commit_mib": round(info.private / 2**20, 2),
            "peak_working_set_mib": round(info.peak_ws / 2**20, 2)}


def window_rect(hwnd):
    rectangle = wt.RECT()
    if not get_rect(hwnd, ct.byref(rectangle)):
        raise ct.WinError(ct.get_last_error())
    return rectangle


def cpu_time(process):
    times = [wt.FILETIME() for _ in range(4)]
    if not get_process_times(int(process._handle), *(ct.byref(value) for value in times)):
        raise ct.WinError(ct.get_last_error())
    return sum((time.dwHighDateTime << 32) | time.dwLowDateTime for time in times[2:]) / 10000


def exercise(binary):
    start = time.perf_counter()
    process = subprocess.Popen([str(binary), "--background"], creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        controller = wait_for(lambda: windows(process.pid, CONTROLLER), "controller")[0]
        if not send_wait(controller, 0, 0, 0, 2, 4000, None):
            raise AssertionError("Controller message loop did not respond")
        ready_ms = round((time.perf_counter() - start) * 1000, 1)
        cold_memory = memory(process)
        assert not windows(process.pid, CARD), "Idle startup created a card window"
        before = foreground()
        start = time.perf_counter()
        post(controller, 0x8006, 0, 0)  # Same dispatch as the tray's sample command.
        visible_cards = lambda: windows(process.pid, CARD, visible=True)
        first = wait_for(visible_cards, "first card")[0]
        first_ms = round((time.perf_counter() - start) * 1000, 1)
        assert foreground() == before, "A card changed the foreground window"
        required = 0x08000000 | 0x00000008 | 0x00080000 | 0x00000080
        assert get_style(first, -20) & required == required, "Missing overlay window style"
        initial = window_rect(first)
        start = time.perf_counter()
        post(controller, 0x8006, 0, 0)
        two_cards = wait_for(lambda: cards if len(cards := visible_cards()) == 2 else None, "next card")
        next_ms = round((time.perf_counter() - start) * 1000, 1)
        assert first in two_cards, "The second card replaced the first"
        wait_for(lambda: abs(window_rect(first).top - initial.top) >= (initial.bottom - initial.top) / 2,
                 "the first card moving into the next slot")
        post(controller, 0x8006, 0, 0)
        wait_for(lambda: len(cards := visible_cards()) == 3 and set(two_cards).issubset(cards),
                 "three cards coexisting")
        post(controller, 0x8006, 0, 0)
        observed = set()
        for _ in range(35):
            observed.add(len(visible_cards()))
            time.sleep(0.01)
        assert max(observed) == 3, f"Expected a strict three-card stack: {observed}"
        wait_for(lambda: first not in visible_cards() and len(visible_cards()) == 3,
                 "the fourth card evicting just the oldest")
        active_memory = memory(process)
        card = visible_cards()[0]
        post(card, 0x0205, 0, 0)
        wait_for(lambda: card not in visible_cards(), "right-click dismissal")
        wait_for(lambda: not windows(process.pid, CARD), "natural expiry and idle window destruction")
        time.sleep(0.1)
        warm_memory = memory(process)
        cpu_start = cpu_time(process)
        time.sleep(3)
        idle_cpu_ms = round(cpu_time(process) - cpu_start, 2)
        post(controller, 0x8009, 0, 0)
        panel = wait_for(lambda: windows(process.pid, PANEL, visible=True), "settings window")[0]
        access = get_control(panel, 120)
        assert access and not is_visible(access), "Portable preview should hide notification access"
        assert not get_control(panel, 101), "General should not mount the duration slider"
        demo = get_control(panel, 121)
        assert demo and is_visible(demo), "The sample button should be visible above the tabs"
        assert post(demo, 0x00F5, 0, 0), "Could not click the sample button"
        sample = wait_for(visible_cards, "sample sent from the settings header")[0]
        post(sample, 0x0205, 0, 0)
        wait_for(lambda: sample not in visible_cards(), "header sample dismissal")
        assert not get_control(panel, 100), "General should not mount appearance controls"
        assert post(panel, 0x0111, 132, 0), "Could not open the GMsg page"
        wait_for(lambda: (add_app := get_control(panel, 165)) and is_visible(add_app), "GMsg page")
        assert get_control(panel, 121) == demo and is_visible(demo)
        assert not get_control(panel, 101) and not get_control(panel, 100)
        assert post(panel, 0x0111, 131, 0), "Could not open Appearance"
        wait_for(lambda: (width := get_control(panel, 100)) and is_visible(width), "Appearance page")
        duration = get_control(panel, 101)
        assert duration and is_visible(duration), "Appearance should show the duration slider"
        assert not get_control(panel, 165)
        assert get_control(panel, 121) == demo and is_visible(demo)
        assert get_class_property(panel, -14) and get_class_property(panel, -34), "Missing window icons"
        panel_memory = memory(process)
        slider = get_control(panel, 100)
        assert slider and post(panel, 0x0114, 5, slider), "Could not start a width slider preview"
        preview = wait_for(visible_cards, "slider preview")[0]
        assert get_style(preview, -20) & 0x20, "The settings preview is not click-through"
        post(controller, 0x8006, 0, 0)
        sample = wait_for(
            lambda: next((card for card in visible_cards() if card != preview), None),
            "notification taking the preview slot",
        )
        assert visible_cards() == [sample], "The notification should replace the slider preview"
        assert not get_style(sample, -20) & 0x20
        assert send_wait(panel, 0x0114, 8, slider, 2, 2000, None), "Could not finish the slider drag"
        assert send_wait(controller, 0, 0, 0, 2, 2000, None), "Controller did not process the change"
        assert visible_cards() == [sample], "Releasing the slider should keep the same notification"
        post(sample, 0x0205, 0, 0)
        wait_for(lambda: not visible_cards(), "sample dismissal")
        assert post(panel, 0x0114, 5, slider), "Could not reopen the slider preview"
        wait_for(visible_cards, "new slider preview")
        post(panel, 0x0010, 0, 0)
        wait_for(lambda: not windows(process.pid, PANEL), "settings destruction")
        wait_for(lambda: not visible_cards(), "preview destruction")
        post(controller, 0x0010, 0, 0)
        assert process.wait(timeout=5) == 0, "Quit returned an error"
        return {
            "windows": platform.version(), "binary_bytes": binary.stat().st_size,
            "controller_ready_ms_upper_bound": ready_ms, "first_sample_visible_ms_upper_bound": first_ms,
            "next_sample_visible_ms_upper_bound": next_ms,
            "cold_idle": cold_memory, "three_sample_cards": active_memory, "warm_idle": warm_memory,
            "settings_visible": panel_memory, "cpu_ms_during_three_seconds_idle": idle_cpu_ms,
            "no_focus_steal": True, "required_styles": True, "stack_push": True, "stack_limit": 3,
            "right_click": True, "settings_pages": True, "slider_preview": True,
            "settings_destroyed": True, "clean_exit": True,
        }
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait()


if __name__ == "__main__":
    report = exercise(Path(sys.argv[1]).resolve())
    print(json.dumps(report, ensure_ascii=False, indent=2))
