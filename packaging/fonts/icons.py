#!/usr/bin/env python3
"""Makes the icon font of the program from icons.txt and Phosphor's own font.

Needs: pip install fonttools skia-pathops, and the regular weight of @phosphor-icons/web.
Usage: packaging/fonts/icons.py path/to/phosphor/src/regular
"""
import re
import sys
from pathlib import Path

import pathops
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path
from fontTools.ttLib import TTFont

FIRST = 0xE000
EM, TOP = 1024, 960
GRID = EM / 24
FOLDER = Path(__file__).parents[2] / "crates/tayya-app/assets/icons"

phosphor = TTFont(Path(sys.argv[1]) / "Phosphor.ttf")
style = (Path(sys.argv[1]) / "style.css").read_text()
codes = {n: int(c, 16) for n, c in re.findall(r'\.ph\.ph-([a-z0-9-]+):before \{\s*content: "\\([0-9a-f]+)"', style)}


def from_phosphor(name):
    pen = TTGlyphPen(None)
    # Some of its shapes are made of others, so each one is written out.
    phosphor.getGlyphSet()[phosphor.getBestCmap()[codes[name]]].draw(pen)
    return pen.glyph()


def own(text):
    whole = pathops.Path()
    for part in text.split("|"):
        shape = pathops.Path()
        # The grid counts down from the top, a font counts up from the line of the text.
        pen = TransformPen(shape.getPen(glyphSet=None), (GRID, 0, 0, -GRID, 0, TOP))
        if part[0] == "o":
            x, y, r = map(float, part.split()[1:])
            parse_path(f"M{x - r} {y}a{r} {r} 0 1 0 {2 * r} 0a{r} {r} 0 1 0 {-2 * r} 0Z", pen)
        else:
            parse_path(part.lstrip("."), pen)
        if part[0] not in "o.":
            shape.stroke(1.5 * GRID, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
        shape.convertConicsToQuads()
        whole = pathops.op(whole, shape, pathops.PathOp.UNION, fix_winding=False)
        # What comes out has no overlaps, but its lines run either way round.
        whole.fillType = pathops.FillType.EVEN_ODD
    pen = TTGlyphPen(None)
    turned(whole).draw(Cu2QuPen(pen, 0.5))
    return pen.glyph()


def turned(path):
    """Turns outer lines clockwise and the holes in them the other way, as a font needs them."""
    parts = [(p, corners(p)) for p in path.contours]
    out = pathops.Path()
    for part, points in parts:
        around = sum(inside(other, points) for p, other in parts if p is not part)
        clockwise = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) < 0
        if clockwise != (around % 2 == 0):
            part.reverse()
        part.draw(out.getPen(glyphSet=None))
    return out


def corners(contour):
    pen = RecordingPen()
    contour.draw(pen)
    # A round line can have no corner at all. Then the points it is pulled to are as good.
    return [p for _, args in pen.value for p in (args[-1:] if args and args[-1] else args) if p]


def inside(around, points):
    """Whether most of the points are inside. One alone could lie on the line itself."""
    hits = 0
    for x, y in points:
        cross = [(a, b) for a, b in zip(around, around[1:] + around[:1]) if (a[1] > y) != (b[1] > y)]
        hits += sum(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > x for a, b in cross) % 2
    return hits * 2 > len(points)


rows = [l.split(None, 1) for l in (FOLDER / "icons.txt").read_text().splitlines() if l.strip() and l[0] != "#"]
glyphs, drawn = {".notdef": TTGlyphPen(None).glyph()}, []
for name, what in rows:
    if what.startswith("draw "):
        glyphs[name] = own(what[5:])
        drawn.append(name)
    else:
        glyphs[name] = from_phosphor(what.strip())

font = FontBuilder(EM, isTTF=True)
font.setupGlyphOrder(list(glyphs))
font.setupCharacterMap({FIRST + i: name for i, (name, _) in enumerate(rows)})
font.setupGlyf(glyphs)
font.setupHorizontalMetrics({n: (EM, getattr(font.font["glyf"][n], "xMin", 0) or 0) for n in glyphs})
font.setupHorizontalHeader(ascent=TOP, descent=TOP - EM)
font.setupOS2(sTypoAscender=TOP, sTypoDescender=TOP - EM, usWinAscent=TOP, usWinDescent=EM - TOP)
font.setupNameTable({"familyName": "Packaging Suite Icons", "styleName": "Regular", "licenseDescription": "Contains icons from Phosphor Icons, MIT License, Copyright (c) 2020-2021 Phosphor Icons"})
font.setupPost()
font.save(FOLDER / "icons.ttf")
print(f"{len(rows)} icons, {len(drawn)} of them our own: {', '.join(drawn)}")
