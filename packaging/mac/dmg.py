#!/usr/bin/env python3
"""Puts the finished Mac program into a disk image (.dmg) without a Mac: a window with the program,
the Applications folder, and an arrow between them.

    packaging/mac/dmg.py "dist/mac/Afifi's Packaging Suite.app" dist/mac/Afifis-Packaging-Suite-mac.dmg

Needs: pip install ds_store mac_alias cairosvg pillow

The image holds a Mac disk (HFS+): blocks of 4 KB, a map of the used ones, and a sorted tree with
every file and folder (the catalog). Apple describes it in Technical Note TN1150. Around it stands
the compressed form that a Mac opens with a double click.
"""
import datetime
import io
import os
import plistlib
import struct
import sys
import uuid
import zlib
from pathlib import Path

import cairosvg
from ds_store import DSStore
from mac_alias import ALIAS_KIND_FILE, Alias, TargetInfo, VolumeInfo
from PIL import Image

BLOCK = 4096
NODE = 8192
WINDOW = (640, 400)
APP_AT, FOLDER_AT = (170, 175), (470, 175)
NOW = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0)
# Macs count the seconds since 1904.
SECONDS = int((NOW - datetime.datetime(1904, 1, 1, tzinfo=datetime.timezone.utc)).total_seconds())


# ---- The files ----------------------------------------------------------------------------------


class Item:
    def __init__(self, name, parent, data=None, mode=0o100644, link=False, hidden=False):
        self.name, self.parent, self.data, self.mode, self.link, self.hidden = name, parent, data, mode, link, hidden
        self.id = 0
        self.start = 0
        self.children = []
        if parent:
            parent.children.append(self)

    @property
    def is_folder(self):
        return self.data is None

    def blocks(self):
        return 0 if self.is_folder else -(-len(self.data) // BLOCK)


def collect(root, path):
    """The program with everything in it."""
    here = Item(path.name, root, mode=0o40755)
    for p in sorted(path.iterdir()):
        if p.is_dir():
            collect(here, p)
        else:
            Item(p.name, here, p.read_bytes(), 0o100755 if os.access(p, os.X_OK) else 0o100644)
    return here


def background():
    """Light, with an arrow from the program to the folder."""
    w, h = WINDOW
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">
      <rect width="{w}" height="{h}" fill="#ECECEA"/>
      <path d="M288 175H352M336 159L352 175L336 191" fill="none" stroke="#111111" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"""
    picture = Image.open(io.BytesIO(cairosvg.svg2png(svg.encode(), output_width=2 * w, output_height=2 * h))).convert("RGB")
    out = io.BytesIO()
    # Twice as many pixels, for the sharp screens of today's Macs.
    picture.save(out, "PNG", dpi=(144, 144), optimize=True)
    return out.getvalue()


# ---- The disk -----------------------------------------------------------------------------------


def key(parent, name):
    text = name.encode("utf-16-be")
    return struct.pack(">HIH", 6 + len(text), parent, len(text) // 2) + text


def order(k):
    """Capital letters count as small ones, as on every Mac disk."""
    return struct.unpack(">I", k[2:6])[0], k[8:].decode("utf-16-be").lower()


def owner(item):
    return struct.pack(">IIBBHI", 0 if item.link else 501, 20, 0, 0, item.mode, 1)


def record(item):
    dates = struct.pack(">5I", SECONDS, SECONDS, SECONDS, SECONDS, 0)
    if item.is_folder:
        folders = sum(c.is_folder for c in item.children)
        flags = 0x4000 if item.hidden else 0
        finder = struct.pack(">4H4H", 0, 0, 0, 0, flags, 0, 0, 0) + bytes(16)
        return struct.pack(">HHII", 1, 0x10, len(item.children), item.id) + dates + owner(item) + finder + struct.pack(">II", 0, folders)
    kind = b"slnkrhap" if item.link else bytes(8)
    finder = kind + struct.pack(">4H", 0x4000 if item.hidden else 0, 0, 0, 0) + bytes(16)
    n = item.blocks()
    fork = struct.pack(">QII", len(item.data), 0, n) + struct.pack(">II", item.start if n else 0, n) + bytes(56)
    return struct.pack(">HHII", 2, 2, 0, item.id) + dates + owner(item) + finder + struct.pack(">II", 0, 0) + fork + bytes(80)


def node(kind, height, records, forward=0, back=0):
    body = bytearray(struct.pack(">IIbBHH", forward, back, kind, height, len(records), 0))
    places = []
    for r in records:
        places.append(len(body))
        body += r
    places.append(len(body))
    room = NODE - len(body) - 2 * len(places)
    assert room >= 0
    return bytes(body) + bytes(room) + b"".join(struct.pack(">H", p) for p in reversed(places))


def tree(records, longest_key, flags):
    """A B-tree with these records, already sorted. Node 0 describes the others."""
    pad = lambda b: b + bytes(len(b) % 2)
    levels, count = [], 0
    level = [(k, pad(k) + d) for k, d in records]
    height = 0
    nodes = [None]
    while level:
        height += 1
        groups, size = [[]], 14
        for k, r in level:
            if size + len(r) + 2 * (len(groups[-1]) + 2) > NODE:
                groups.append([])
                size = 14
            groups[-1].append((k, r))
            size += len(r)
        first = len(nodes)
        for i, g in enumerate(groups):
            forward = first + i + 1 if i + 1 < len(groups) else 0
            back = first + i - 1 if i else 0
            nodes.append(node(-1 if height == 1 else 0, height, [r for _, r in g], forward, back))
        if height == 1:
            levels, count = [first, first + len(groups) - 1], len(level)
        if len(groups) == 1:
            break
        level = [(g[0][0], pad(g[0][0]) + struct.pack(">I", first + i)) for i, g in enumerate(groups)]
    total = max(len(nodes), 4)
    used = bytearray(NODE - 14 - 106 - 128 - 8)
    for i in range(len(nodes)):
        used[i // 8] |= 0x80 >> (i % 8)
    root = len(nodes) - 1
    first, last = levels or (0, 0)
    head = struct.pack(">HIIIIHHIIHIBBI", height, root if count else 0, count, first, last, NODE, longest_key, total, total - len(nodes), 0, NODE, 0, 0xCF if longest_key > 100 else 0, flags)
    nodes[0] = node(1, 0, [head + bytes(106 - len(head)), bytes(128), bytes(used)])
    return b"".join(nodes) + bytes(NODE * (total - len(nodes)))


def disk(name, app):
    root = Item(name, None, mode=0o40755)
    root.id, root.parent_id = 2, 1
    program = collect(root, app)
    Item("Applications", root, b"/Applications", 0o120755, link=True)
    folder = Item(".background", root, mode=0o40755, hidden=True)
    picture = Item("picture.png", folder, background())
    look = Item(".DS_Store", root, bytes(16384), hidden=True)

    items = []

    def number(i):
        for c in i.children:
            c.id = 16 + len(items)
            items.append(c)
            number(c)

    number(root)
    look.data = window(name, program.name, folder, picture)

    def catalog():
        out = []
        for i in [root] + items:
            up = i.parent.id if i.parent else 1
            text = i.name.encode("utf-16-be")
            out.append((key(up, i.name), record(i)))
            out.append((key(i.id, ""), struct.pack(">HHIH", 3 if i.is_folder else 4, 0, up, len(text) // 2) + text))
        out.sort(key=lambda r: order(r[0]))
        return tree(out, 516, 6)

    extents = tree([], 10, 2)
    sizes = [len(catalog()) // BLOCK, len(extents) // BLOCK]
    # Block 0 holds the start of the disk; then the map, both trees and the files.
    total = 64
    while True:
        bitmap = -(-total // (8 * BLOCK))
        need = 1 + bitmap + sum(sizes) + sum(i.blocks() for i in items) + 1
        if total >= need + 32:
            break
        total = need + 64
    at = 1
    map_at, at = at, at + bitmap
    extents_at, at = at, at + sizes[1]
    catalog_at, at = at, at + sizes[0]
    for i in items:
        if i.blocks():
            i.start, at = at, at + i.blocks()

    used = bytearray(bitmap * BLOCK)
    for b in [*range(at), total - 1]:
        used[b // 8] |= 0x80 >> (b % 8)
    fork = lambda start, blocks: struct.pack(">QII", blocks * BLOCK, blocks * BLOCK, blocks) + struct.pack(">II", start, blocks) + bytes(56)
    folders = sum(i.is_folder for i in items)
    head = struct.pack(">2sHI4sI", b"H+", 4, 0x100, b"10.0", 0)
    head += struct.pack(">4I", SECONDS, SECONDS, 0, SECONDS)
    head += struct.pack(">IIIII", len(items) - folders, folders, BLOCK, total, total - at - 1)
    head += struct.pack(">IIIIIQ", at, 65536, 65536, 16 + len(items), 1, 1)
    # The folder that opens by itself, and a number that tells this disk from others.
    head += struct.pack(">8I", 0, 0, 2, 0, 0, 0, *struct.unpack(">II", uuid.uuid4().bytes[:8]))
    head += fork(map_at, bitmap) + fork(extents_at, sizes[1]) + fork(catalog_at, sizes[0]) + bytes(80) + bytes(80)
    assert len(head) == 512

    data = bytearray(total * BLOCK)
    put = lambda block, b: data.__setitem__(slice(block * BLOCK, block * BLOCK + len(b)), b)
    data[1024:1536] = head
    data[-1024:-512] = head
    put(map_at, used)
    put(extents_at, extents)
    put(catalog_at, catalog())
    for i in items:
        if i.blocks():
            put(i.start, i.data)
    return bytes(data)


def window(volume, program, folder, picture):
    """The notes of the Finder: how big the window is, its picture, and where the icons stand."""
    local = NOW.astimezone(datetime.timezone.utc)
    alias = Alias()
    alias.volume = VolumeInfo(volume, local, b"H+", 0, 0, bytes(2))
    alias.volume.posix_path = "/Volumes/" + volume
    alias.target = TargetInfo(ALIAS_KIND_FILE, picture.name, folder.id, picture.id, local, bytes(4), bytes(4))
    alias.target.folder_name = folder.name
    alias.target.carbon_path = f"{volume}:{folder.name}:\0{picture.name}"
    alias.target.posix_path = f"/{folder.name}/{picture.name}"
    path = "/tmp/store-%d" % os.getpid()
    with DSStore.open(path, "w+") as d:
        d["."]["vSrn"] = ("long", 1)
        d["."]["bwsp"] = {
            "ShowStatusBar": False, "ShowToolbar": False, "ShowTabView": False, "ShowPathbar": False, "ShowSidebar": False,
            "ContainerShowSidebar": False, "SidebarWidth": 0, "WindowBounds": "{{240, 180}, {%d, %d}}" % WINDOW,
        }  # fmt: skip
        d["."]["icvp"] = {
            "viewOptionsVersion": 1, "arrangeBy": "none", "iconSize": 112.0, "textSize": 13.0, "gridSpacing": 100.0, "gridOffsetX": 0.0,
            "gridOffsetY": 0.0, "labelOnBottom": True, "showIconPreview": True, "showItemInfo": False, "backgroundType": 2,
            "backgroundColorRed": 0.925, "backgroundColorGreen": 0.925, "backgroundColorBlue": 0.918, "backgroundImageAlias": alias.to_bytes(),
        }  # fmt: skip
        d[program]["Iloc"] = APP_AT
        d["Applications"]["Iloc"] = FOLDER_AT
        # Should hidden files be shown, they stay out of the picture.
        d[".background"]["Iloc"] = (170, 700)
        d[".DS_Store"]["Iloc"] = (470, 700)
    data = Path(path).read_bytes()
    os.remove(path)
    return data


# ---- The compressed form -------------------------------------------------------------------------


def compress(data):
    """Pieces of 256 KB, each packed by itself, with a list of them at the end."""
    sector, piece = 512, 512 * 512
    checksum = lambda v: struct.pack(">II", 2, 32) + struct.pack(">I", v) + bytes(124)
    out, rows = bytearray(), []
    for at in range(0, len(data), piece):
        part = data[at : at + piece]
        place = (at // sector, len(part) // sector)
        if not any(part):
            rows.append(struct.pack(">IIQQQQ", 2, 0, *place, len(out), 0))
            continue
        packed = zlib.compress(part, 9)
        rows.append(struct.pack(">IIQQQQ", 0x80000005, 0, *place, len(out), len(packed)))
        out += packed
    sectors = len(data) // sector
    rows.append(struct.pack(">IIQQQQ", 0xFFFFFFFF, 0, sectors, 0, len(out), 0))
    whole = zlib.crc32(data)
    table = struct.pack(">4sIQQQII", b"mish", 1, 0, sectors, 0, piece // sector + 8, 0) + bytes(24) + checksum(whole) + struct.pack(">I", len(rows)) + b"".join(rows)
    entry = {"Attributes": "0x0050", "CFName": "whole disk (Apple_HFS : 0)", "Data": table, "ID": "0", "Name": "whole disk (Apple_HFS : 0)"}
    xml = plistlib.dumps({"resource-fork": {"blkx": [entry], "plst": []}})
    end = struct.pack(">4sIII", b"koly", 4, 512, 1) + struct.pack(">QQQQQ", 0, 0, len(out), 0, 0) + struct.pack(">II", 1, 1) + uuid.uuid4().bytes
    end += checksum(zlib.crc32(bytes(out))) + struct.pack(">QQ", len(out), len(xml)) + bytes(120)
    end += checksum(zlib.crc32(struct.pack(">I", whole))) + struct.pack(">IQ", 1, sectors) + bytes(12)
    assert len(end) == 512
    return bytes(out) + xml + end


if __name__ == "__main__":
    app, result = Path(sys.argv[1]), Path(sys.argv[2])
    raw = disk(app.stem, app)
    if len(sys.argv) > 3:
        Path(sys.argv[3]).write_bytes(raw)
    result.write_bytes(compress(raw))
    print(f"Ready: {result}, {result.stat().st_size / 1e6:.1f} MB")
