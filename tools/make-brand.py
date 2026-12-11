"""Build the Quadton brand files from the q mark.

The mark is the yellow q on transparency: a thick bowl with a notch at the
upper left and a long stem. Everything is drawn at 4x and scaled down so the
edges stay smooth at 16 px.
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
YELLOW = (251, 208, 32, 255)
INK = (28, 28, 30, 255)
SCALE = 4
SIZE = 1024


def q_mark(size: int = SIZE) -> Image.Image:
    """The q on a transparent square."""
    big = size * SCALE
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)

    # Bowl: a thick ring, centred a little left of the stem.
    cx, cy = big * 0.445, big * 0.41
    outer = big * 0.293
    inner = big * 0.161
    draw.ellipse((cx - outer, cy - outer, cx + outer, cy + outer), fill=YELLOW)
    draw.ellipse((cx - inner, cy - inner, cx + inner, cy + inner), fill=(0, 0, 0, 0))

    # Stem: overlaps the bowl on the right, then runs down past the baseline.
    stem_left = big * 0.60
    stem_right = big * 0.735
    stem_top = big * 0.34
    stem_bottom = big * 0.885
    draw.rounded_rectangle(
        (stem_left, stem_top, stem_right, stem_bottom),
        radius=big * 0.062,
        fill=YELLOW,
    )

    # The notch: one clean radial cut at the upper left of the bowl.
    start, end = math.radians(202), math.radians(220)
    notch = [(cx, cy)]
    for step in range(21):
        angle = start + (end - start) * step / 20
        notch.append(
            (
                cx + (outer + big * 0.02) * math.cos(angle),
                cy + (outer + big * 0.02) * math.sin(angle),
            )
        )
    draw.polygon(notch, fill=(0, 0, 0, 0))

    return image.resize((size, size), Image.LANCZOS)


def banner() -> Image.Image:
    """The wordmark for light surfaces: yellow q, dark 'quadton'."""
    width, height = 1584, 396
    image = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    mark = q_mark(300)
    image.alpha_composite(mark, (8, 48))

    font = ImageFont.truetype("/tmp/fonts/Poppins-Bold.ttf", 232)
    draw = ImageDraw.Draw(image)
    draw.text((330, 62), "quadton", font=font, fill=INK)
    return image


def main() -> None:
    icons = ROOT / "src-tauri" / "icons"
    public = ROOT / "public"
    assets = ROOT / "assets"
    for folder in (icons, public, assets):
        folder.mkdir(parents=True, exist_ok=True)

    mark = q_mark(SIZE)
    mark.save(assets / "icon-1024.png")
    mark.save(icons / "icon.png")
    mark.resize((32, 32), Image.LANCZOS).save(icons / "32x32.png")
    mark.resize((128, 128), Image.LANCZOS).save(icons / "128x128.png")
    mark.resize((256, 256), Image.LANCZOS).save(icons / "128x128@2x.png")
    mark.resize((64, 64), Image.LANCZOS).save(icons / "64x64.png")

    # One multi-size .ico for the exe, the installer and the taskbar.
    mark.save(
        icons / "icon.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )

    # The UI favicon and the small q used on the dark tile in the sidebar.
    mark.resize((64, 64), Image.LANCZOS).save(public / "favicon.png")
    mark.resize((128, 128), Image.LANCZOS).save(public / "q-mark.png")

    banner().save(public / "banner.png")
    banner().save(assets / "banner.png")

    print("brand files written")


if __name__ == "__main__":
    main()
