#!/usr/bin/env python3
"""Reads a finished MSIX file the way Windows does and stops at the first thing that is wrong:
every 64 KB block against its checksum, every file in the lists, and every picture's size.

    packaging/windows/store/check.py dist/windows/Afifis-Packaging-Suite-Store.msix
"""
import base64
import hashlib
import re
import struct
import sys
import zipfile
import zlib
import xml.etree.ElementTree as ET
from urllib.parse import unquote

MAP = "{http://schemas.microsoft.com/appx/2010/blockmap}"
path = sys.argv[1]
raw = open(path, "rb").read()
package = zipfile.ZipFile(path)
inside = {unquote(i.filename): i for i in package.infolist()}
listed = {f.get("Name").replace("\\", "/"): f for f in ET.fromstring(package.read("AppxBlockMap.xml"))}
signature = {"AppxSignature.p7x", "AppxMetadata/CodeIntegrity.cat"}
assert set(inside) - signature == set(listed) | {"AppxBlockMap.xml", "[Content_Types].xml"}, "a file is missing from a list"

for name, entry in listed.items():
    info = inside[name]
    head = struct.unpack("<2H", raw[info.header_offset + 26 : info.header_offset + 30])
    assert int(entry.get("LfhSize")) == 30 + sum(head), f"{name}: wrong header size"
    assert int(entry.get("Size")) == info.file_size, f"{name}: wrong size"
    at, total = info.header_offset + 30 + sum(head), 0
    for block in entry.findall(f"{MAP}Block"):
        if info.compress_type:
            size = int(block.get("Size"))
            content = zlib.decompressobj(-15).decompress(raw[at : at + size])
        else:
            size = min(65536, info.file_size - total)
            content = raw[at : at + size]
        assert base64.b64encode(hashlib.sha256(content).digest()).decode() == block.get("Hash"), f"{name}: wrong checksum"
        at, total = at + size, total + len(content)
    assert total == info.file_size, f"{name}: blocks are missing"

for name in inside:
    if name.endswith(".png"):
        content = package.read(name)
        assert len(content) < 204800, f"{name}: over 200 KB"
        size = re.search(r"(\d+)x(\d+)", name)
        if size:
            assert struct.unpack(">2I", content[16:24]) == tuple(map(int, size.groups())), f"{name}: wrong size"

manifest = package.read("AppxManifest.xml").decode()
assert "{" not in manifest, "a value in the manifest was not filled in"
for asset in re.findall(r"Assets\\[\w.]+", manifest):
    assert asset.replace("\\", "/") in inside, f"{asset} is missing"
version = [int(n) for n in re.search(r'<Identity[^>]* Version="([\d.]+)"', manifest).group(1).split(".")]
assert len(version) == 4 and version[0] > 0 and version[3] == 0, "the Store refuses this version number"
print(f"Fine: {len(listed)} files, version {'.'.join(map(str, version))}")
