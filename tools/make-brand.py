"""Build the Quadton brand files from the q mark.

The mark is the yellow q on transparency: a thick bowl with a gap at the upper
left, a gap where the stem joins, and a long stem with a slanted cut at the
bottom. Everything is drawn at 4x and scaled down so the edges stay smooth at
16 px. Brand yellow is #FBD020.
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
YELLOW = (251, 208, 32, 255)
INK = (28, 28, 30, 255)
SCALE = 4
SIZE = 1024


def _slash(draw, cx, cy, start, reach, angle_deg, width, fill):
    """A thin straight cut along one radius, for the two gaps in the mark."""
    angle = math.radians(angle_deg)
    dx, dy = math.cos(angle), math.sin(angle)
    nx, ny = -dy, dx
    draw.polygon(
        [
            (cx + dx * start - nx * width, cy + dy * start - ny * width),
            (cx + dx * reach - nx * width, cy + dy * reach - ny * width),
            (cx + dx * reach + nx * width, cy + dy * reach + ny * width),
            (cx + dx * start + nx * width, cy + dy * start + ny * width),
        ],
        fill=fill,
    )


def q_mark(size: int = SIZE) -> Image.Image:
    """The q on a transparent square."""
    big = size * SCALE
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)

    cx, cy = big * 0.495, big * 0.338
    outer = big * 0.247
    inner = big * 0.130

    # Bowl: a thick ring.
    draw.ellipse((cx - outer, cy - outer, cx + outer, cy + outer), fill=YELLOW)
    draw.ellipse((cx - inner, cy - inner, cx + inner, cy + inner), fill=(0, 0, 0, 0))

    # Stem: overlaps the bowl on the right, then runs down with a slanted cut.
    radius = big * 0.05
    stem_left = big * 0.645
    stem_right = big * 0.746
    stem_top = big * 0.318
    stem_left_bottom = big * 0.790
    stem_right_bottom = big * 0.898
    draw.rounded_rectangle(
        (stem_left, stem_top, stem_right, stem_top + radius * 2),
        radius=radius,
        fill=YELLOW,
    )
    draw.rectangle(
        (stem_left, stem_top + radius, stem_right, stem_left_bottom),
        fill=YELLOW,
    )
    draw.polygon(
        [
            (stem_left, stem_left_bottom - 1),
            (stem_right, stem_left_bottom - 1),
            (stem_right, stem_right_bottom),
        ],
        fill=YELLOW,
    )

    # Two clean gaps: one at the upper left of the bowl, one where the stem
    # joins the bowl.
    _slash(
        draw,
        cx,
        cy,
        inner * 0.92,
        outer * 1.04,
        207,
        big * 0.013,
        (0, 0, 0, 0),
    )
    _slash(
        draw,
        cx,
        cy,
        inner * 0.94,
        outer * 1.02,
        47,
        big * 0.013,
        (0, 0, 0, 0),
    )

    return image.resize((size, size), Image.LANCZOS)


def banner() -> Image.Image:
    """The wordmark for light surfaces: yellow q, dark 'quadton'."""
    font = ImageFont.truetype("/tmp/fonts/Poppins-Bold.ttf", 232)
    probe = ImageDraw.Draw(Image.new("RGBA", (1, 1)))
    left, top, right, bottom = probe.textbbox((0, 0), "quadton", font=font)
    text = Image.new("RGBA", (right - left + 8, bottom - top + 8), (0, 0, 0, 0))
    ImageDraw.Draw(text).text((4 - left, 4 - top), "quadton", font=font, fill=INK)

    mark_size = 300
    mark = q_mark(mark_size)
    gap = 24
    margin = 10
    width = margin + mark_size + gap + text.width + margin
    height = mark_size + margin * 2
    image = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    image.alpha_composite(mark, (margin, margin))
    image.alpha_composite(
        text, (margin + mark_size + gap, (height - text.height) // 2)
    )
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
