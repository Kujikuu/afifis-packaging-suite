#!/usr/bin/env python3
"""Draws the pages of the Windows installer in Afifi's fonts and colours, for every usual scale of
a Windows screen. setup.nsi shows them and puts the places to click on top.

Needs: pip install cairosvg pillow (with raqm, for Arabic). Run it after a change here:
packaging/windows/pages.py
"""
import io
import re
from pathlib import Path

import cairosvg
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
APP, TEXT = ROOT / "crates/tayya-app/assets", ROOT / "crates/tayya-text/assets"
VERSION = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(), re.M).group(1)
OWN = ROOT / "private-fonts"
ARABIC = [OWN / "SomarSans-Regular.otf", OWN / "SomarSans-SemiBold.otf"]
if not all(f.exists() for f in ARABIC):
    ARABIC = [TEXT / "NotoSansArabic-Regular.ttf", TEXT / "NotoSansArabic-SemiBold.ttf"]
FONTS = {
    ("en", False): TEXT / "Geist-Regular.ttf",
    ("en", True): APP / "Geist-SemiBold.ttf",
    ("ar", False): ARABIC[0],
    ("ar", True): ARABIC[1],
}
# At 100%: the window, the black band, and where the words are. setup.nsi has the same numbers.
WIDTH, HEIGHT, BAND, EDGE = 560, 340, 220, 36
BUTTON = (232, 44)  # top and height
LINK = (290, 20)
BLACK, STONE, INK, MUTED = "#111111", "#CFCFCB", "#111111", "#5C5C58"

WORDS = {
    "en": {
        "about": ["Design boxes, fold them in 3D", "and prepare them for print."],
        "version": f"Version {VERSION}",
        "install": "Install",
        "folder": "Change the folder",
        "busy": "Installing",
        "ready": "Ready",
        "where": ["You'll find it in the Start menu", "and on the desktop."],
        "open": "Open",
    },
    "ar": {
        "about": ["صمّم العلب، واطوِها 3D،", "وجهّزها للمطبعة."],
        "version": f"إصدار {VERSION}",
        "install": "تثبيت",
        "folder": "تغيير المجلد",
        "busy": "جارٍ التثبيت",
        "ready": "جاهز",
        "where": ["ستجده في قائمة Start", "وعلى سطح المكتب."],
        "open": "افتح البرنامج",
    },
}


class Page:
    def __init__(self, lang, scale):
        self.lang, self.k = lang, scale
        self.picture = Image.new("RGB", (self.px(WIDTH), self.px(HEIGHT)), "white")
        self.draw = ImageDraw.Draw(self.picture)
        left = WIDTH - BAND if lang == "ar" else 0
        self.box(left, 0, BAND, HEIGHT)
        logo = re.search(r"<svg[^>]*>(.*)</svg>", re.sub(r"<metadata>.*?</metadata>", "", (ROOT / "packaging/icon/logo/afifi-icon-black.svg").read_text(), flags=re.S), re.S)
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 55.18 37.7838"><g fill="{STONE}">{logo.group(1).replace("#111111", STONE)}</g></svg>'
        w = self.px(122)
        mark = Image.open(io.BytesIO(cairosvg.svg2png(svg.encode(), output_width=w * 4))).convert("RGBA")
        mark = mark.resize((w, round(w * mark.height / mark.width)), Image.LANCZOS)
        self.picture.paste(mark, (self.px(left + BAND / 2) - w // 2, (self.picture.height - mark.height) // 2), mark)
        # The part for the words, and the side that they start from.
        self.left = (0 if lang == "ar" else BAND) + EDGE
        self.right = self.left + WIDTH - BAND - 2 * EDGE

    def px(self, v):
        return round(v * self.k)

    def box(self, x, y, w, h):
        self.draw.rectangle((self.px(x), self.px(y), self.px(x + w) - 1, self.px(y + h) - 1), fill=BLACK)

    def text(self, y, words, size, strong=False, color=INK, lang=None):
        """`y` is where the letters stand."""
        font = ImageFont.truetype(str(FONTS[lang or self.lang, strong]), size * self.k)
        x, side = (self.right, "r") if self.lang == "ar" else (self.left, "l")
        self.write(x, y, words, font, color, side)

    def write(self, x, y, words, font, color, side):
        # Somar Sans has no Latin letters of its own, so these are drawn piece by piece in Geist.
        parts = re.findall(r"[A-Za-z0-9.]+|[^A-Za-z0-9.]+", words) if self.lang == "ar" and re.search(r"[^\x00-\x7f]", words) else [words]
        def way(part):
            return "rtl" if re.search(r"[^\x00-\x7f]", part) or part == "." and self.lang == "ar" else "ltr"

        latin = ImageFont.truetype(str(FONTS["en", "SemiBold" in font.path]), font.size)
        chosen = [latin if re.match(r"[A-Za-z0-9.]", p) and p != "." else font for p in parts]
        wide = [f.getlength(p, direction=way(p)) for f, p in zip(chosen, parts)]
        at = self.k * x - (sum(wide) / 2 if side == "m" else sum(wide) if side == "r" else 0)
        order = list(zip(chosen, parts, wide))
        for f, p, w in reversed(order) if self.lang == "ar" else order:
            self.draw.text((at, self.px(y)), p, font=f, fill=color, anchor="ls", direction=way(p))
            at += w

    def button(self, words):
        self.box(self.left, BUTTON[0], self.right - self.left, BUTTON[1])
        font = ImageFont.truetype(str(FONTS[self.lang, True]), 14 * self.k)
        self.write((self.left + self.right) / 2, BUTTON[0] + 27, words, font, "white", "m")

    def save(self, name):
        path = HERE / "pages" / f"{self.lang}-{name}-{round(self.k * 100)}.bmp"
        self.picture.quantize(64, dither=Image.Dither.NONE).save(path)


for lang, w in WORDS.items():
    for percent in (100, 125, 150, 175, 200):
        p = Page(lang, percent / 100)
        p.text(80, "Afifi's Packaging Suite", 21, True, lang="en")
        for i, line in enumerate(w["about"]):
            p.text(110 + 20 * i, line, 14, color=MUTED)
        p.text(158, w["version"], 12, color=MUTED)
        p.button(w["install"])
        font = ImageFont.truetype(str(FONTS[lang, False]), 13 * p.k)
        p.write((p.left + p.right) / 2, LINK[0] + 14, w["folder"], font, MUTED, "m")
        p.save("start")

        p = Page(lang, percent / 100)
        p.text(177, w["busy"], 21, True)
        p.save("busy")

        p = Page(lang, percent / 100)
        p.text(112, w["ready"], 21, True)
        for i, line in enumerate(w["where"]):
            p.text(142 + 20 * i, line, 14, color=MUTED)
        p.button(w["open"])
        p.save("done")
