"""Draw the original Glance Notify project mark in Windows package sizes."""
from pathlib import Path

from PIL import Image, ImageDraw


ROOT = Path(__file__).resolve().parents[1]


def mark(size):
    image = Image.new("RGBA", (512, 512))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((30, 30, 482, 482), 116, fill="#142337")
    draw.rounded_rectangle((94, 155, 420, 357), 57, fill="#243954", outline="#a1bbd0", width=11)
    draw.rounded_rectangle((127, 193, 185, 251), 16, fill="#7ad9b5")
    draw.rounded_rectangle((211, 207, 374, 232), 12, fill="#c1cfdf")
    draw.rounded_rectangle((127, 276, 374, 304), 14, fill="#f0f6ff")
    return image.resize((size, size), Image.Resampling.LANCZOS)


if __name__ == "__main__":
    package = ROOT / "packaging" / "Assets"
    media = ROOT / "docs" / "media"
    package.mkdir(parents=True, exist_ok=True)
    media.mkdir(parents=True, exist_ok=True)
    for name, size in {"StoreLogo": 50, "Square150x150Logo": 150, "Square44x44Logo": 44}.items():
        mark(size).save(package / f"{name}.png")
    mark(256).save(media / "icon.png")
    mark(32).save(media / "tray.png")
