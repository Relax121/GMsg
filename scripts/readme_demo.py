"""Encode the bilingual README loops from GMsg's synthetic --export-readme frames."""
import csv
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter
from readme_media import MEDIA, native_image

SIZE = (960, 480)
FRONT = 310


def backdrop():
    # A soft abstract backdrop, independent of the user's desktop.
    image = Image.new("RGB", (240, 120))
    for y in range(image.height):
        for x in range(image.width):
            u, v = x / 240, y / 120
            glow = math.exp(-((u - .81)**2 * 5 + (v - .1)**2 * 2))
            ridge = v - .88 + .46 * math.sin(u * 2.3 - .32)
            sweep = math.exp(-10 * ridge**2) * (1 - u)
            edge = math.exp(-80 * (ridge - .07)**2) * (1 - u)
            image.putpixel((x, y), (
                int(20 + 60*glow + 10*sweep + 14*edge),
                int(30 + 61*glow + 49*sweep + 22*edge),
                int(59 + 113*glow + 104*sweep + 23*edge),
            ))
    return image.resize(SIZE, Image.Resampling.BICUBIC).convert("RGBA")


def pointer():
    p = Image.new("RGBA", (104, 132))
    outline = [(2, 2), (2, 34), (10, 26), (16, 39), (22, 36), (16, 24), (29, 24)]
    pts = [(x*3, y*3) for x, y in outline]
    draw = ImageDraw.Draw(p)
    draw.polygon(pts, "#ffffff")
    draw.line(pts + pts[:1], "#0d1222", width=5, joint="curve")
    return p.resize((35, 44), Image.Resampling.LANCZOS)


def layer(card):
    shadow = Image.new("RGBA", (card.width + 96, card.height + 96))
    shadow.paste((3, 9, 26, 130), (48, 60, 48+card.width, 60+card.height), card.getchannel("A"))
    shadow = shadow.filter(ImageFilter.GaussianBlur(15))
    shadow.alpha_composite(card, (48, 48))
    return shadow


def cursor(t):
    keys = [(0, 990, 450), (360, 990, 450), (800, 769, 373),
            (1440, 769, 373), (1850, 742, 237), (2580, 742, 237),
            (2880, 769, 373), (2960, 769, 373), (3260, 990, 450)]
    for (a, x, y), (b, xx, yy) in zip(keys, keys[1:]):
        if a <= t <= b:
            p = .5 - .5 * math.cos(math.pi * (t - a) / (b - a))
            return round(x + (xx-x)*p), round(y + (yy-y)*p)
    return keys[-1][1:]


def encode(staged, out, lang):
    bg, arrow = backdrop(), pointer()
    cards = {(i, pin): layer(native_image(staged / f"{lang}-{i}-{str(pin).lower()}.bgra"))
             for i in range(3) for pin in [True, False]}
    edges = {i: native_image(staged / f"edge-{i}.bgra") for i in [1, 2]}
    with (staged / "spread.csv").open(encoding="ascii", newline="") as file:
        timeline = list(csv.reader(file))
    # Start with all three cards readable, including in static GIF previews.
    first = next(i for i, row in enumerate(timeline) if row[0] == "1200")
    frames, durations, last = [], [], None
    for stamp, y1, a1, y2, a2 in timeline[first:] + timeline[:first]:
        x, y = cursor(int(stamp))
        state = x, y, y1, a1, y2, a2
        if state == last:
            durations[-1] += 20
            continue
        last = state
        scene = bg.copy()
        for i, dy, alpha in [(2, int(y2), float(a2)), (1, int(y1), float(a1)), (0, 0, 1)]:
            pinned = 112 <= x < 848 and FRONT-dy <= y < FRONT-dy+108
            if not alpha:
                img, top, alpha = edges[i], FRONT-14*i, .85 if i == 1 else .65
            else:
                img, top = cards[i, pinned], FRONT-dy-48
            if alpha < 1:
                img = img.copy()
                img.putalpha(img.getchannel("A").point(lambda a: round(a * alpha)))
            scene.alpha_composite(img, ((SIZE[0]-img.width)//2, top))
        scene.alpha_composite(arrow, (x, y))
        frames.append(scene.convert("RGB"))
        durations.append(20)
    samples = Image.new("RGB", (SIZE[0], SIZE[1]*3))
    for i, frame in enumerate([frames[0], frames[len(frames)//2], frames[-1]]):
        samples.paste(frame, (0, i*SIZE[1]))
    palette = samples.quantize(colors=256)
    indexed = [frame.quantize(palette=palette, dither=Image.Dither.NONE) for frame in frames]
    indexed[0].save(out / f"demo.{lang}.gif", save_all=True, append_images=indexed[1:],
                    duration=durations, loop=0, optimize=False, disposal=1)


if __name__ == "__main__":
    staged = Path(sys.argv[1])
    out = MEDIA / f"v{sys.argv[2]}"
    out.mkdir(exist_ok=True)
    for lang in ["en", "zh-CN"]:
        encode(staged, out, lang)
