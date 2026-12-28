#!/usr/bin/env python3
"""Packs the Windows program as an MSIX file for the Microsoft Store.

Build the program first (packaging/windows/build-on-linux.sh), fill in identity.toml, then run:
    packaging/windows/store/pack.py
The result is dist/windows/Afifis-Packaging-Suite-Store.msix, without a signature: the Store signs
it. Needs only Python 3.11 or newer.

An MSIX file is a ZIP with three extra files: AppxManifest.xml says what the app is,
AppxBlockMap.xml holds a checksum for every 64 KB of every file, and [Content_Types].xml names the
kind of each file.
"""
import base64
import hashlib
import re
import struct
import sys
import tomllib
import zlib
from pathlib import Path
from urllib.parse import quote
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROGRAM = ROOT / "target/x86_64-pc-windows-gnu/release/tayya.exe"
RESULT = ROOT / "dist/windows/Afifis-Packaging-Suite-Store.msix"
BLOCK = 64 * 1024
KINDS = {
    "exe": "application/x-msdownload",
    "png": "image/png",
    "pri": "application/octet-stream",
    "txt": "text/plain",
    "xml": "application/vnd.ms-appx.manifest+xml",
}


def store_version():
    """The Store wants four numbers, the first not 0 and the last 0. So 0.6.0 becomes 1.6.0.0."""
    text = (ROOT / "Cargo.toml").read_text()
    major, minor, patch = re.search(r'^version = "(\d+)\.(\d+)\.(\d+)"', text, re.M).groups()
    return f"{int(major) + 1}.{minor}.{patch}.0"


def manifest(identity):
    text = (HERE / "AppxManifest.xml").read_text()
    values = {
        "NAME": identity["name"],
        "PUBLISHER": identity["publisher"],
        "PUBLISHER_NAME": identity["publisher_name"],
        "APP_NAME": identity["app_name"],
        "VERSION": store_version(),
    }
    for key, value in values.items():
        text = text.replace("{" + key + "}", escape(value, {'"': "&quot;"}))
    return text.encode()


def checked(identity):
    """Stops here on values that the Store would refuse later."""
    wrong = [k for k, v in identity.items() if not v.strip() or v == "FILL-IN"]
    if not re.fullmatch(r"[A-Za-z0-9.-]{3,50}", identity["name"]):
        wrong.append("name")
    if not identity["publisher"].startswith("CN="):
        wrong.append("publisher")
    if wrong:
        sys.exit(f"Fill in {', '.join(dict.fromkeys(wrong))} in {HERE / 'identity.toml'}")
    return identity


class Package:
    """The ZIP. Every block is compressed so that Windows can check and unpack it by itself."""

    def __init__(self):
        self.data = bytearray()
        self.index = bytearray()
        self.count = 0
        self.map = []

    def add(self, name, content, in_map=True):
        squeeze = not name.endswith(".png")
        packer = zlib.compressobj(9, zlib.DEFLATED, -15)
        body, blocks = bytearray(), []
        for at in range(0, len(content), BLOCK):
            block = content[at : at + BLOCK]
            packed = packer.compress(block) + packer.flush(zlib.Z_FULL_FLUSH) if squeeze else block
            checksum = base64.b64encode(hashlib.sha256(block).digest()).decode()
            size = f' Size="{len(packed)}"' if squeeze else ""
            blocks.append(f'<Block Hash="{checksum}"{size}/>')
            body += packed
        if squeeze:
            body += packer.flush()

        zip_name = name if name.startswith("[") else quote(name, safe="/!$&'()+,;=@~")
        zip_name = zip_name.encode()
        # Version, flags, method, time, date (1 January 1980), checksum, sizes, length of the name
        facts = struct.pack(
            "<5H3I2H", 20, 0, 8 if squeeze else 0, 0, 0x21, zlib.crc32(content), len(body), len(content), len(zip_name), 0
        )
        start = len(self.data)
        self.data += b"PK\3\4" + facts + zip_name + body
        self.index += b"PK\1\2" + struct.pack("<H", 45) + facts + struct.pack("<3H2I", 0, 0, 0, 0, start) + zip_name
        self.count += 1
        if in_map:
            shown = escape(name.replace("/", "\\"), {'"': "&quot;"})
            self.map.append(
                f'<File Name="{shown}" Size="{len(content)}" LfhSize="{30 + len(zip_name)}">{"".join(blocks)}</File>'
            )

    def finish(self):
        """The list of files, in the 64-bit form that Windows expects."""
        start = len(self.data)
        self.data += self.index
        end = len(self.data)
        self.data += b"PK\6\6" + struct.pack("<Q2H2I4Q", 44, 45, 45, 0, 0, self.count, self.count, end - start, start)
        self.data += b"PK\6\7" + struct.pack("<IQI", 0, end, 1)
        self.data += b"PK\5\6" + struct.pack("<4H2IH", 0, 0, 0xFFFF, 0xFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0)
        return bytes(self.data)


def pack(identity):
    files = {"PackagingSuite.exe": PROGRAM, "licenses.txt": ROOT / "packaging/licenses.txt"}
    files |= {f"Assets/{p.name}": p for p in sorted((HERE / "assets").glob("*.png"))}
    # Sharper icons for screens at 150% and more. Only Microsoft's makepri.exe can make this file.
    if (HERE / "resources.pri").exists():
        files["resources.pri"] = HERE / "resources.pri"

    package = Package()
    for name, path in files.items():
        package.add(name, path.read_bytes())
    package.add("AppxManifest.xml", manifest(identity))

    head = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
    package.add(
        "AppxBlockMap.xml",
        f'{head}<BlockMap xmlns="http://schemas.microsoft.com/appx/2010/blockmap" '
        f'HashMethod="http://www.w3.org/2001/04/xmlenc#sha256">{"".join(package.map)}</BlockMap>'.encode(),
        in_map=False,
    )
    used = {name.rsplit(".", 1)[1] for name in files} | {"xml"}
    kinds = "".join(f'<Default ContentType="{KINDS[e]}" Extension="{e}"/>' for e in sorted(used))
    package.add(
        "[Content_Types].xml",
        f'{head}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{kinds}'
        '<Override ContentType="application/vnd.ms-appx.blockmap+xml" PartName="/AppxBlockMap.xml"/></Types>'.encode(),
        in_map=False,
    )
    return package.finish()


if __name__ == "__main__":
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "identity.toml"
    identity = checked(tomllib.loads(source.read_text()))
    RESULT.parent.mkdir(parents=True, exist_ok=True)
    RESULT.write_bytes(pack(identity))
    print(f"Ready: {RESULT.relative_to(ROOT)}, version {store_version()}, {RESULT.stat().st_size / 1e6:.1f} MB")
