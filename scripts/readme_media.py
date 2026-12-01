"""Compose documented sample cards and the real settings window on a staged desktop."""
import csv
import os
import struct
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[1]
MEDIA = ROOT / "docs" / "media"
FONTS = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Fonts"
SIZE = (960, 540)


def font(size, *, bold=False, mono=False):
    name = "consola.ttf" if mono else "msyhbd.ttc" if bold else "msyh.ttc"
    return ImageFont.truetype(FONTS / name, size)


def label(draw, xy, value, size=13, fill="#738a9e", *, bold=False, mono=False):
    draw.text(xy, value, font=font(size, bold=bold, mono=mono), fill=fill)


def native_image(path):
    data = path.read_bytes()
    width, height = struct.unpack("<ii", data[:8])
    if width < 1 or height < 1 or len(data) != 8 + width * height * 4:
        raise ValueError(f"Bad native bitmap {path}")
    return Image.frombytes("RGBa", (width, height), data[8:], "raw", "BGRa").convert("RGBA")


def stage():
    image = Image.new("RGBA", SIZE, "#101f2f")
    draw = ImageDraw.Draw(image)
    for y in range(SIZE[1]):
        draw.line((0, y, SIZE[0], y), fill=(16 + y // 36, 32 + y // 32, 48 + y // 24))
    draw.rounded_rectangle((32, 32, 927, 488), 15, fill="#122235", outline="#42546a", width=1)
    draw.rounded_rectangle((33, 33, 926, 86), 14, fill="#1b2b3f")
    draw.rectangle((33, 69, 926, 89), fill="#1b2b3f")
    draw.line((34, 89, 926, 89), fill="#385066")
    label(draw, (54, 51), "评审工作区", 16, "#e0ecf7", bold=True)
    label(draw, (799, 54), "通知交互规范", 13, "#9fb5c9")
    draw.rectangle((34, 90, 223, 485), fill="#172739")
    draw.line((223, 90, 223, 486), fill="#384d63")
    label(draw, (55, 112), "项目文档", 13, "#a8bed2", bold=True)
    draw.rounded_rectangle((45, 147, 210, 182), 6, fill="#253c53")
    for y, text in [(153, "交互规范.md"), (198, "跨屏验收.md"), (234, "发布清单.md")]:
        label(draw, (57, y), text, 14, "#d2dfeb")
    code = [
        "# 通知交互规范", "", "## 窗口定位", "",
        "根据当前显示器的工作区计算可用坐标。", "靠近屏幕边缘时保留任务栏的操作空间。", "",
        "## 生命周期", "", "进入 → 停留 → 淡出", "",
        "鼠标移入时暂存剩余时长。", "移出后恢复倒计时。", "",
        "## 压力场景", "", "当新消息快速连续到达时，优先显示最新消息。",
        "确认正文后把修改同步到发布清单，再交给下一位审阅者。",
        "若还有问题，记录所在章节、复现步骤和下次确认时间。",
        "交付前核对附件、会议链接和最后的更新时间。",
    ]
    for index, text in enumerate(code):
        y = 106 + index * 20
        label(draw, (250, y + 1), f"{index + 1:02}", 12, "#72869b", mono=True)
        label(draw, (282, y), text, 14, "#a2dfcb" if text.startswith("#") else "#a7bed2")
    draw.rectangle((0, 507, 960, 540), fill="#111d2b")
    draw.line((0, 506, 960, 506), fill="#374a5e")
    for x, shade in zip((449, 475, 501), ("#82b9ee", "#c4a36e", "#69b5aa")):
        draw.rounded_rectangle((x, 516, x + 13, 529), 3, fill=shade)
    label(draw, (890, 514), "15:00", 13, "#c1d1e0", mono=True)
    return image


def paste(image, card, x, y, opacity=1.0):
    if opacity < 1.0:
        card = card.copy()
        card.putalpha(card.getchannel("A").point(lambda value: round(value * max(0.0, opacity))))
    image.alpha_composite(card, (x, y))


def stack(timeline, cards, background):
    frames = []
    duration = []
    last = None
    with timeline.open(newline="", encoding="utf-8") as file:
        for stamp, *values in csv.reader(file):
            stamp = int(stamp)
            if last is not None:
                duration.append(stamp - last)
            last = stamp
            scene = background.copy()
            entries = [int(value) for value in values]
            for start in range(0, len(entries), 4):
                sample, x, y, alpha = entries[start:start + 4]
                if alpha:
                    paste(scene, cards[sample], x, y, alpha / 255)
            frames.append(scene.convert("RGB"))
    duration.append(duration[-1])
    return frames, duration


def comparison(background, native, compact):
    canvas = Image.new("RGBA", (1280, 490), "#101a29")
    draw = ImageDraw.Draw(canvas)
    for x, title, card in [(20, "Windows 11 原生横幅", native), (650, "GMsg · 默认双行", compact)]:
        preview = background.copy()
        paste(preview, card, SIZE[0] - 14 - card.width, 506 - 14 - card.height)
        preview = preview.resize((610, 343), Image.Resampling.LANCZOS)
        draw.rounded_rectangle((x, 20, x + 609, 441), 14, fill="#16263a", outline="#344b63")
        label(draw, (x + 16, 34), title, 21, "#ebf3fc", bold=True)
        label(draw, (x + 420, 41), f"{card.width} × {card.height} DIP", 15, "#a8c0d7")
        canvas.alpha_composite(preview, (x, 77))
    label(draw, (22, 455), "同一条合成消息 · 相同工作区和比例 · Windows 横幅尺寸取自本机截图", 15, "#a8c0d7")
    return canvas.convert("RGB")


def matrix(images):
    canvas = Image.new("RGBA", (960, 446), "#152537")
    draw = ImageDraw.Draw(canvas)
    label(draw, (33, 25), "同一张卡片，五种展示方式", 24, "#ebf2f8", bold=True)
    label(draw, (35, 62), "宽度和密度控制占位，不透明度控制底色。", 14, "#aac0d6")
    entries = [
        (0, "双行 · 默认", "312 × 50 DIP", 35, 112),
        (1, "窄版", "220 × 50 DIP", 500, 112),
        (2, "宽版", "420 × 50 DIP", 35, 227),
        (3, "单行 · 胶囊", "312 × 34 DIP", 500, 227),
        (4, "半透明背景", "65% 不透明度", 35, 342),
    ]
    for index, heading, specification, x, y in entries:
        label(draw, (x, y), heading, 16, "#e2edf7", bold=True)
        label(draw, (x + 166, y + 3), specification, 12, "#acc0d4", mono=specification.isascii())
        if index == 4:
            for line in range(3):
                label(draw, (x + 4, y + 27 + line * 16), "配置更新  ·  预览参数  ·  应用工作区  ·  消息生命周期", 12, "#7891a7")
        paste(canvas, images[index], x, y + 29)
    return canvas.convert("RGB")


def main(staged):
    MEDIA.mkdir(parents=True, exist_ok=True)
    cards = [[native_image(staged / f"card-{variant}-{sample}.bgra") for sample in range(4)] for variant in range(5)]
    panel = native_image(staged / "settings.bgra")
    border = Image.new("RGB", panel.size)
    frame = ImageChops.difference(panel.convert("RGB"), border).getbbox()
    if frame:
        panel = panel.crop(frame)
    background = stage()
    frames, durations = stack(staged / "stack.csv", cards[0], background)
    frames[0].save(MEDIA / "live.gif", save_all=True, append_images=frames[1:], duration=durations, loop=0, optimize=True)
    with Image.open(MEDIA / "native-toast.png") as native:
        comparison(background, native.convert("RGBA"), cards[0][0]).save(MEDIA / "native-comparison.png", optimize=True)
    matrix([group[0] for group in cards]).save(MEDIA / "sizes.png", optimize=True)
    large = background.copy()
    paste(large, cards[2][0], 944 - cards[2][0].width, 440)
    large.convert("RGB").save(MEDIA / "large.png", optimize=True)
    settings = background.copy()
    if panel.width > 530 or panel.height > 440:
        panel.thumbnail((530, 440), Image.Resampling.LANCZOS)
    paste(settings, panel, 54, 66)
    paste(settings, cards[0][0], 944 - cards[0][0].width, 440)
    settings.convert("RGB").save(MEDIA / "settings.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
