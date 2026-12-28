#!/usr/bin/env python3
"""Makes the icon of the program and of its project files in every size and format.

Everything comes from Afifi's own logo files in packaging/icon/logo. Their shapes are never
changed: only the corners of the tile, the room around it, and how much of it the logo takes.
Needs: pip install cairosvg pillow. Run it after a change here: packaging/icon/make.py
"""
import io
import re
from pathlib import Path

import cairosvg
from PIL import Image

HERE = Path(__file__).parent
ROOT = HERE.parent.parent


def shapes(name):
    """What is drawn in a logo file, without the notes that the design program left in it."""
    text = (HERE / "logo" / f"{name}.svg").read_text()
    text = re.sub(r"<metadata>.*?</metadata>", "", text, flags=re.S)
    return re.search(r"<svg[^>]*>(.*)</svg>", text, re.S).group(1)


# The tile is 84 wide. First its black area, then the logo in the middle.
AREA, LOGO = re.match(r"(<rect[^>]*/>)(.*)", shapes("afifi-icon-tile-black"), re.S).groups()
BLACK = shapes("afifi-icon-black")


def svg(body, box):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}">{body}</svg>'


def tile(size, corner):
    """The black tile. In the smallest sizes the logo takes more of it, so that its lines stay clear."""
    k = {16: 1.36, 20: 1.36, 24: 1.3, 32: 1.24}.get(size, 1.0)
    logo = f'<g fill="#CFCFCB" transform="translate(42 42) scale({k}) translate(-42 -42)">{LOGO}</g>'
    return AREA.replace("<rect ", f'<rect rx="{corner}" ') + logo


def app(size):
    return svg(tile(size, 12), "0 0 84 84")


def mac_app(size):
    """Icons on a Mac have rounder corners and a margin around the tile."""
    room = 4 if size <= 32 else 10.2
    return svg(tile(size, 18.8), f"{-room} {-room} {84 + 2 * room} {84 + 2 * room}")


def page(size):
    """A sheet of paper with a folded corner and the black logo on it."""
    small = size <= 32
    edge = 10 if small else 5
    # The logo file is 55.18 wide and 37.78 high.
    k, y = (2.8 if size <= 24 else 2.5, 150) if small else (2.25, 148)
    sheet = "M62 10H152L212 70V230A16 16 0 0 1 196 246H60A16 16 0 0 1 44 230V26A16 16 0 0 1 60 10Z"
    return svg(
        f'<path fill="#fff" stroke="#B9B9B4" stroke-width="{edge}" stroke-linejoin="round" d="{sheet}"/>'
        f'<path fill="#ECECEA" stroke="#B9B9B4" stroke-width="{edge}" stroke-linejoin="round" d="M152 10V58A12 12 0 0 0 164 70H212Z"/>'
        f'<g fill="#111111" transform="translate(128 {y}) scale({k}) translate(-27.59 -18.89)">{BLACK}</g>',
        "0 0 256 256",
    )


def picture(draw, size):
    data = cairosvg.svg2png(draw(size).encode(), output_width=size * 4, output_height=size * 4)
    return Image.open(io.BytesIO(data)).convert("RGBA").resize((size, size), Image.LANCZOS)


def store_tile(width, height, share):
    """A black area for the Microsoft Store. The logo takes this share of its height, in the middle."""
    k = share * height / 37.78
    logo = f'<g fill="#CFCFCB" transform="translate({width / 2} {height / 2}) scale({k}) translate(-27.59 -18.89)">{BLACK}</g>'
    data = svg(f'<rect width="{width}" height="{height}" fill="#111111"/>{logo}', f"0 0 {width} {height}")
    big = cairosvg.svg2png(data.encode(), output_width=width * 4, output_height=height * 4)
    return Image.open(io.BytesIO(big)).convert("RGB").resize((width, height), Image.LANCZOS)


def icns(draw, path):
    """One PNG for each size that a Mac asks for."""
    kinds = [("icp4", 16), ("icp5", 32), ("ic11", 32), ("ic12", 64), ("ic07", 128), ("ic13", 256), ("ic08", 256), ("ic14", 512), ("ic09", 512), ("ic10", 1024)]
    parts = b""
    for name, size in kinds:
        out = io.BytesIO()
        picture(draw, size).save(out, "PNG")
        parts += name.encode() + (len(out.getvalue()) + 8).to_bytes(4, "big") + out.getvalue()
    path.write_bytes(b"icns" + (len(parts) + 8).to_bytes(4, "big") + parts)


def ico(draw, path):
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    all_of_them = [picture(draw, s) for s in sizes]
    all_of_them[-1].save(path, format="ICO", sizes=[(s, s) for s in sizes], append_images=all_of_them[:-1])


(HERE / "app.svg").write_text(app(256))
(HERE / "project.svg").write_text(page(256))
icns(mac_app, ROOT / "packaging/mac/app.icns")
icns(page, ROOT / "packaging/mac/project.icns")
ico(app, ROOT / "packaging/windows/app.ico")
ico(page, ROOT / "packaging/windows/project.ico")
for s in (48, 256):
    picture(app, s).save(ROOT / f"packaging/linux/app-{s}.png")
    picture(page, s).save(ROOT / f"packaging/linux/project-{s}.png")
store = ROOT / "packaging/windows/store/assets"
store.mkdir(exist_ok=True)
for name, width, height, share in [
    ("StoreLogo", 50, 50, 0.46),
    ("Square44x44Logo", 44, 44, 0.46),
    ("Square71x71Logo", 71, 71, 0.4),
    ("Square150x150Logo", 150, 150, 0.34),
    ("Wide310x150Logo", 310, 150, 0.34),
    ("Square310x310Logo", 310, 310, 0.34),
]:
    store_tile(width, height, share).save(store / f"{name}.png", optimize=True)
picture(page, 256).save(store / "Project.png", optimize=True)
picture(app, 256).save(ROOT / "crates/tayya-app/assets/icon.png")
# The exported web page shows the black logo beside the name.
(ROOT / "crates/tayya-app/assets/logo/web.svg").write_text(
    svg(f'<g fill="#111111">{BLACK}</g>', "0 0 55.18 37.7838").replace("<svg ", '<svg width="38" height="26" aria-hidden="true" ')
)
