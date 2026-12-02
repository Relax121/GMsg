"""Compose README feature animations from the native export and synthetic examples."""

import csv
import os
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from readme_media import MEDIA, PANEL_AT, SettingsStage, corner, cursor, desktop, gif, native_image, stack


INK = "#f1f5ff"
MUTED = "#b8c4da"
SURFACE = "#151a28"
EDGE = "#343f56"
ACCENT = "#78acff"
FONT_DIR = Path(os.environ["WINDIR"]) / "Fonts"
LABEL = ImageFont.truetype(str(FONT_DIR / "msyh.ttc"), 17)
TITLE = ImageFont.truetype(str(FONT_DIR / "msyhbd.ttc"), 24)
SMALL = ImageFont.truetype(str(FONT_DIR / "msyh.ttc"), 14)


def caption(scene, label):
    scene = scene.copy()
    draw = ImageDraw.Draw(scene)
    width = draw.textlength(label, font=LABEL)
    draw.rounded_rectangle((28, 459, 58 + width, 491), 8, fill=SURFACE, outline=EDGE)
    draw.text((43, 475), label, font=LABEL, fill=INK, anchor="lm")
    return scene


def diagram(scene, box, heading, scope="Windows · 流程示意"):
    """Add a labeled schematic for a surface owned by Windows or another app."""
    scene = scene.copy()
    draw = ImageDraw.Draw(scene)
    left, top, _, _ = box
    draw.rounded_rectangle(box, 13, fill=SURFACE, outline=EDGE)
    draw.text((left + 20, top + 15), scope, font=SMALL, fill=MUTED)
    draw.text((left + 20, top + 43), heading, font=TITLE, fill=INK)
    return scene, draw


def play(media, name, steps):
    frames, durations = zip(*steps)
    gif(media / name, frames, durations)


def arrivals_demo(media, staged, desktop_frame):
    document, draw = diagram(desktop_frame, (28, 35, 535, 355), "发布检查", scope="示例文档")
    draw.text((48, 130), "核对通知权限和开机自启。", font=LABEL, fill=MUTED)
    draw.text((48, 172), "检查宽度、高度和通知堆叠。", font=LABEL, fill=MUTED)
    frames, durations = stack(staged, document, until=2100)
    for index, frame in enumerate(frames):
        text = "记录验收结果。" if index >= 27 else "记录验收"
        draw = ImageDraw.Draw(frame)
        draw.text((48, 214), text, font=LABEL, fill=INK)
        x = 51 + draw.textlength(text, font=LABEL)
        draw.line((x, 214, x, 237), fill=ACCENT, width=2)
    steps = [(caption(frame, "通知依次出现，最多三张"), duration) for frame, duration in zip(frames, durations)]
    visible = frames[-1]

    def quiet_panel(background, enabled):
        scene, draw = diagram(background, (631, 35, 923, 159), "请勿打扰")
        state = "已开启" if enabled else "已关闭"
        draw.text((651, 129), state, font=LABEL, fill=INK, anchor="lm")
        draw.rounded_rectangle((853, 115, 899, 141), 13, fill=ACCENT if enabled else EDGE)
        x = 885 if enabled else 867
        draw.ellipse((x - 8, 120, x + 8, 136), fill=INK)
        return scene

    off = quiet_panel(visible, False)
    document.paste(visible.crop((28, 35, 536, 357)), (28, 35))
    on = quiet_panel(document, True)
    steps.extend([
        (caption(visible, "三张卡片，键盘焦点仍留在当前窗口"), 1050),
        (cursor(caption(off, "开启 Windows「请勿打扰」"), (877, 128)), 950),
        (cursor(caption(on, "卡片收起，暂停弹出"), (877, 128), pressed=True), 260),
        (caption(on, "卡片收起，暂停弹出"), 1800),
    ])
    play(media, "notifications-and-dnd.gif", steps)


def hover_demo(media, staged, desktop_frame):
    frames, durations = stack(staged, desktop_frame, timeline="hover.csv")
    steps = []
    for index, (frame, duration) in enumerate(zip(frames, durations)):
        stamp = index * 50
        if stamp < 2050:
            label, point = "通知入栈", (930, 355)
        elif stamp < 5300:
            label, point = "悬停的卡片留在原位，其他卡片照常进出", (924, 390)
        elif stamp < 5650:
            label, point = "移开鼠标，继续倒计时", (930, 355)
        elif stamp < 6200:
            label, point = "右键关闭另一张卡片", (923, 474)
        else:
            label, point = "悬停过的卡片随后淡出", (930, 355)
        scene = caption(frame, label)
        steps.append((cursor(scene, point, pressed=5800 <= stamp < 6050), duration))
    play(media, "hover-and-dismiss.gif", steps)


def center_panel(scene, toast, *, duplicate=False):
    scene, _ = diagram(scene, (560, 28, 932, 437), "通知中心")
    note = toast.resize((328, round(328 * toast.height / toast.width)), Image.Resampling.LANCZOS)
    scene.paste(note, (580, 115), note)
    if duplicate:
        scene.paste(note, (580, 229), note)
    return scene


def open_demo(media, desktop_frame, card, toast):
    incoming = desktop_frame.copy()
    corner(incoming, card)
    start = caption(incoming, "左键点击合成 Windows 通知的卡片")
    match = caption(center_panel(desktop_frame, toast), "通知中心找到唯一匹配")
    unique, draw = diagram(desktop_frame, (28, 28, 544, 272), "评审稿", scope="示例通知的目标")
    draw.text((48, 135), "评审稿已更新，下午三点确认交互细节。", font=LABEL, fill=INK)
    unique = caption(unique, "打开通知指向的内容")
    ambiguous = caption(center_panel(desktop_frame, toast, duplicate=True), "有多条相同通知时，留在通知中心")
    play(media, "open-original-notification.gif", [
        (cursor(start, (919, 474)), 900),
        (cursor(start, (919, 474), pressed=True), 280),
        (match, 1350),
        (unique, 1450),
        (start, 720),
        (cursor(start, (919, 474), pressed=True), 280),
        (ambiguous, 2050),
    ])


def app_notification_panel(scene, banners):
    scene, draw = diagram(scene, (550, 54, 932, 380), "Windows PowerShell", scope="系统 → 通知 · 流程示意")
    for y, label, active in [
        (164, "通知", True),
        (215, "显示通知横幅", banners),
        (266, "在通知中心显示通知", True),
    ]:
        fill = ACCENT if active else SURFACE
        draw.rounded_rectangle((575, y, 596, y + 21), 4, fill=fill, outline=ACCENT, width=2)
        if active:
            draw.line([(580, y + 10), (585, y + 15), (592, y + 6)], fill=SURFACE, width=2)
        draw.text((609, y + 10), label, font=LABEL, fill=INK, anchor="lm")
    return scene


def banners_demo(media, stage, positions, card, toast):
    settings = stage.frame("settings-connected")
    button = stage.point(positions["system-notifications"])
    start = caption(settings, "在 GMsg 点击「系统通知设置」")
    app = caption(app_notification_panel(stage.background, True), "进入发送通知的应用")
    change = caption(app_notification_panel(stage.background, False), "取消「显示通知横幅」，保留通知中心")
    received = center_panel(stage.background, toast)
    corner(received, card)
    play(media, "keep-notification-center.gif", [
        (cursor(start, button), 1100),
        (cursor(start, button, pressed=True), 270),
        (app, 1000),
        (cursor(app, (585, 225)), 650),
        (cursor(change, (585, 225), pressed=True), 300),
        (change, 1200),
        (caption(received, "GMsg 仍可弹出卡片，Win + N 可回看"), 1800),
    ])


def tray_demo(media, stage, positions):
    tray_icon = (866, 512)
    with Image.open(MEDIA / "branding" / "tray.png") as icon:
        icon = icon.convert("RGBA").resize((22, 22), Image.Resampling.LANCZOS)

    def tray(scene):
        scene = scene.copy()
        scene.alpha_composite(icon, tray_icon)
        return scene

    tray_click = (877, 523)
    start = caption(tray(stage.background), "点击托盘里的 GMsg 图标")
    settings = tray(stage.frame("settings-connected"))
    startup = stage.point(positions["startup"])
    on = tray(stage.frame("settings-startup"))
    close = (stage.point(stage.bounds[2:])[0] - 21, PANEL_AT[1] + 15)
    close_frame = caption(on, "关闭设置后，GMsg 仍在托盘运行")
    closed = caption(tray(stage.background), "设置已关闭，托盘图标还在")
    update = stage.point(positions["updates"])
    update_frame = caption(on, "再次打开设置，点击「检查更新」")
    browser, draw = diagram(tray(stage.background), (28, 30, 576, 194),
                            "GMsg Releases", scope="默认浏览器 · 流程示意")
    draw.text((48, 145), "github.com/Relax121/GMsg/releases/latest", font=LABEL, fill=ACCENT)
    play(media, "settings-and-tray.gif", [
        (cursor(start, tray_click), 780),
        (cursor(start, tray_click, pressed=True), 220),
        (cursor(caption(settings, "安装版可开启「开机自启」"), startup), 1040),
        (cursor(caption(on, "开机自启已开启"), startup, pressed=True), 850),
        (cursor(close_frame, close), 750),
        (cursor(close_frame, close, pressed=True), 210),
        (closed, 1300),
        (cursor(start, tray_click, pressed=True), 250),
        (cursor(update_frame, update), 1100),
        (cursor(update_frame, update, pressed=True), 220),
        (caption(browser, "发布页在默认浏览器中打开"), 1750),
    ])


def main(staged, version):
    media = MEDIA / f"v{version}"
    background = desktop(media)
    stage = SettingsStage(staged, background)
    card = native_image(staged / "card-system-demo.bgra")
    with (staged / "settings.csv").open(newline="", encoding="utf-8") as file:
        positions = {name: (int(x), int(y)) for name, x, y in csv.reader(file)}
    with Image.open(MEDIA / "v0.2.0" / "native-toast.png") as original:
        toast = original.convert("RGBA")
    arrivals_demo(media, staged, background)
    hover_demo(media, staged, background)
    open_demo(media, background, card, toast)
    banners_demo(media, stage, positions, card, toast)
    tray_demo(media, stage, positions)


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2])
