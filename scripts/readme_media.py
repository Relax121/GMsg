"""Compose native sample cards and settings captures for the Chinese README."""
import csv
import struct
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageOps


ROOT = Path(__file__).resolve().parents[1]
MEDIA = ROOT / "docs" / "media"
SIZE = (960, 540)
WORK_BOTTOM = 506
MARGIN = 14
PANEL_AT = (28, 24)


def native_image(path):
    data = path.read_bytes()
    width, height = struct.unpack("<ii", data[:8])
    if width < 1 or height < 1 or len(data) != 8 + width * height * 4:
        raise ValueError(f"Bad native bitmap {path}")
    return Image.frombytes("RGBa", (width, height), data[8:], "raw", "BGRa").convert("RGBA")


def desktop(media):
    with Image.open(media / "source" / "desktop-background.png") as original:
        # Frame the wallpaper above the shortcut overlay in the supplied desktop image.
        wallpaper = original.crop((0, 0, original.width, round(original.height * 0.83)))
        background = Image.new("RGBA", SIZE, original.getpixel((original.width // 2, original.height - 1)))
        background.paste(ImageOps.fit(wallpaper, (SIZE[0], WORK_BOTTOM), Image.Resampling.LANCZOS))
    return background


def gif(path, frames, durations):
    samples = Image.new("RGB", (SIZE[0], SIZE[1] * 3))
    for index, frame in enumerate((frames[0], frames[len(frames) // 3], frames[len(frames) * 2 // 3])):
        samples.paste(frame, (0, index * SIZE[1]))
    palette = samples.quantize(colors=256)
    first, *rest = (frame.convert("RGB").quantize(palette=palette, dither=Image.Dither.NONE) for frame in frames)
    first.save(path, save_all=True, append_images=rest, duration=durations, loop=0, optimize=True)


def stack(staged, background, *, timeline="stack.csv", until=None):
    cards = [native_image(staged / f"card-0-{sample}.bgra") for sample in range(4)]
    frames = []
    timestamps = []
    with (staged / timeline).open(newline="", encoding="utf-8") as file:
        for stamp, *values in csv.reader(file):
            stamp = int(stamp)
            if until is not None and stamp > until:
                break
            timestamps.append(stamp)
            scene = background.copy()
            entries = [int(value) for value in values]
            for start in range(0, len(entries), 4):
                sample, x, y, alpha = entries[start:start + 4]
                if alpha:
                    card = cards[sample].copy()
                    if alpha < 255:
                        card.putalpha(card.getchannel("A").point(lambda value: round(value * alpha / 255)))
                    scene.alpha_composite(card, (x, y))
            frames.append(scene.convert("RGB"))
    durations = [end - start for start, end in zip(timestamps, timestamps[1:])]
    return frames, durations + [durations[-1]]


def corner(scene, card):
    scene.alpha_composite(card, (SIZE[0] - MARGIN - card.width, WORK_BOTTOM - MARGIN - card.height))


class SettingsStage:
    def __init__(self, staged, background):
        self.staged = staged
        self.background = background
        panel = native_image(staged / "settings.bgra").convert("RGB")
        self.bounds = ImageChops.difference(panel, Image.new("RGB", panel.size)).getbbox()
        if self.bounds is None:
            raise ValueError("The native settings capture is blank")
        left, top, right, bottom = self.bounds
        self.scale = min(540 / (right - left), 418 / (bottom - top))

    def size(self, image):
        return tuple(round(side * self.scale) for side in image.size)

    def point(self, position):
        return tuple(
            offset + round((coordinate - edge) * self.scale)
            for offset, coordinate, edge in zip(PANEL_AT, position, self.bounds[:2])
        )

    def frame(self, panel, card=None, *, menu=None):
        scene = self.background.copy()
        panel = native_image(self.staged / f"{panel}.bgra").crop(self.bounds)
        scene.alpha_composite(panel.resize(self.size(panel), Image.Resampling.LANCZOS), PANEL_AT)
        if menu is not None:
            popup = native_image(self.staged / "density-menu.bgra")
            scene.alpha_composite(popup.resize(self.size(popup), Image.Resampling.LANCZOS), self.point(menu))
        if card is not None:
            corner(scene, card)
        return scene


def cursor(frame, position, *, pressed=False):
    scene = frame.copy()
    draw = ImageDraw.Draw(scene)
    x, y = position
    if pressed:
        draw.ellipse((x - 11, y - 11, x + 11, y + 11), outline="#8ac2ff", width=2)
    points = [(0, 0), (0, 17), (4, 13), (8, 21), (11, 19), (8, 12), (15, 12)]
    draw.polygon([(x + dx, y + dy) for dx, dy in points], fill="#ffffff", outline="#111827", width=1)
    return scene


def width_demo(stage, positions, destination):
    frames = []
    for name, position in positions.items():
        if not name.isdecimal():
            continue
        card = native_image(stage.staged / f"preview-{name}.bgra")
        frame = stage.frame(f"width-{name}", card)
        frames.append(cursor(frame, stage.point(position), pressed=True))
    gif(
        destination,
        frames + frames[-2::-1],
        [900] + [130] * (len(frames) - 2) + [1150] + [120] * (len(frames) - 2) + [850],
    )


def height_demo(stage, positions, default, double, destination):
    menu = positions["menu"]
    arrow = stage.point(positions["density"])
    # The first row is the two-line option.
    option = stage.point((menu[0] + round(25 / stage.scale), menu[1] + round(14 / stage.scale)))
    closed = stage.frame("settings", default)
    opened = stage.frame("settings", default, menu=menu)
    selected = stage.frame("density-double", double)
    frames = [
        cursor(closed, arrow),
        cursor(opened, arrow, pressed=True),
        cursor(opened, option),
        cursor(opened, option, pressed=True),
        cursor(selected, option),
        selected,
    ]
    gif(destination, frames, [1000, 350, 740, 230, 620, 1300])


def main(staged, version):
    media = MEDIA / f"v{version}"
    background = desktop(media)
    frames, durations = stack(staged, background)
    gif(media / "notification-stack.gif", frames, durations)

    default = native_image(staged / "card-0-0.bgra")
    double = native_image(staged / "card-3-0.bgra")
    stage = SettingsStage(staged, background)
    stage.frame("settings", default).convert("RGB").save(media / "settings-default.png", optimize=True)

    with (staged / "settings.csv").open(newline="", encoding="utf-8") as file:
        positions = {name: (int(x), int(y)) for name, x, y in csv.reader(file)}
    width_demo(stage, positions, media / "adjust-width.gif")
    height_demo(stage, positions, default, double, media / "adjust-height.gif")

    with Image.open(MEDIA / "v0.2.0" / "native-toast.png") as native:
        comparison = Image.new("RGBA", (960, 300))
        for index, card in enumerate((native.convert("RGBA"), default)):
            scene = background.copy()
            corner(scene, card)
            comparison.paste(scene.crop((480, 240, 960, 540)), (index * 480, 0))
        comparison.convert("RGB").save(media / "native-comparison.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2])
