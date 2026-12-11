"""Build the Quadton brand files from the owner's real art.

Input: assets/icon-1024.png (the yellow q on a transparent 1024 canvas) and
assets/banner.png (the "q quadton" wordmark on transparency). Everything else
is derived from those two files, so the mark can never drift from the source.
assets/icon.svg is the same 1024 PNG embedded in an SVG wrapper, for the places
that ask for a vector file.
"""

import base64
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ICON = ROOT / "assets" / "icon-1024.png"
BANNER = ROOT / "assets" / "banner.png"
SIZE = 1024


def q_mark(size: int) -> Image.Image:
    """The real q, resized from the source at 1024."""
    source = Image.open(ICON).convert("RGBA")
    if source.size != (SIZE, SIZE):
        raise SystemExit("assets/icon-1024.png must be 1024x1024")
    if size == SIZE:
        return source.copy()
    return source.resize((size, size), Image.LANCZOS)


def q_crop(size: int = 256) -> Image.Image:
    """The q cut from the source, centred on a transparent square."""
    source = q_mark(SIZE)
    box = source.getchannel("A").getbbox()
    if box is None:
        raise SystemExit("assets/icon-1024.png is fully transparent")
    cut = source.crop(box)
    side = max(cut.size)
    margin = round(side * 0.04)
    canvas = Image.new("RGBA", (side + margin * 2, side + margin * 2), (0, 0, 0, 0))
    canvas.alpha_composite(
        cut,
        (
            (canvas.width - cut.width) // 2,
            (canvas.height - cut.height) // 2,
        ),
    )
    return canvas.resize((size, size), Image.LANCZOS)


def banner() -> Image.Image:
    """The real wordmark. Never stretched: it is only copied."""
    return Image.open(BANNER).convert("RGBA")


def icon_svg() -> str:
    """The real q mark, base64 inside an SVG of the same 1024 box."""
    data = base64.b64encode(ICON.read_bytes()).decode("ascii")
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" '
        'viewBox="0 0 1024 1024">\n'
        '  <image width="1024" height="1024" '
        f'href="data:image/png;base64,{data}"/>\n'
        "</svg>\n"
    )


def main() -> None:
    icons = ROOT / "src-tauri" / "icons"
    public = ROOT / "public"
    for folder in (icons, public):
        folder.mkdir(parents=True, exist_ok=True)

    mark = q_mark(SIZE)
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
    q_crop(256).save(public / "q-mark.png")

    banner().save(public / "banner.png")

    # The SVG is not drawn: it carries the source PNG itself.
    (ROOT / "assets" / "icon.svg").write_text(icon_svg(), encoding="utf-8")

    print("brand files written from the real art")


if __name__ == "__main__":
    main()
