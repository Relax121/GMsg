"""Export the approved GMsg logo at the sizes used by the app."""
from pathlib import Path

from PIL import Image


ROOT = Path(__file__).resolve().parents[1]


def mark(source, size):
    padding = size // 16
    side = size - 2 * padding
    resized = source.resize((side, side), Image.Resampling.LANCZOS)
    image = Image.new("RGBA", (size, size))
    image.paste(resized, (padding, padding))
    return image


if __name__ == "__main__":
    package = ROOT / "packaging" / "Assets"
    media = ROOT / "docs" / "media"
    package.mkdir(parents=True, exist_ok=True)
    with Image.open(media / "logo-source.png") as original:
        source = original.convert("RGBA")
    for name, size in {"StoreLogo": 50, "Square150x150Logo": 150, "Square44x44Logo": 44}.items():
        mark(source, size).save(package / f"{name}.png")
    mark(source, 256).save(media / "icon.png")
    mark(source, 32).save(media / "tray.png")
