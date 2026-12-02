"""Export the approved GMsg logo at the sizes used by the app."""
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw


ROOT = Path(__file__).resolve().parents[1]
TASKBAR_SIZES = (16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256)


def mark(source, size):
    crop_x = round(source.width * 0.105)
    crop_y = round(source.height * 0.105)
    cropped = source.crop((crop_x, crop_y, source.width - crop_x, source.height - crop_y))
    image = cropped.resize((size, size), Image.Resampling.LANCZOS)
    supersample = size * 4
    mask = Image.new("L", (supersample, supersample))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, supersample - 1, supersample - 1),
                                           radius=round(supersample * 0.22), fill=255)
    image.putalpha(ImageChops.multiply(image.getchannel("A"), mask.resize(image.size, Image.Resampling.LANCZOS)))
    return image


if __name__ == "__main__":
    package = ROOT / "packaging" / "Assets"
    media = ROOT / "docs" / "media" / "branding"
    package.mkdir(parents=True, exist_ok=True)
    with Image.open(media / "logo-source.png") as original:
        source = original.convert("RGBA")
    for name, size in {"StoreLogo": 50, "Square150x150Logo": 150, "Square44x44Logo": 44}.items():
        mark(source, size).save(package / f"{name}.png")
    for size in TASKBAR_SIZES:
        mark(source, size).save(package / f"Square44x44Logo.targetsize-{size}.png", optimize=True)
    mark(source, 256).save(media / "icon.png")
    mark(source, 32).save(media / "tray.png")
