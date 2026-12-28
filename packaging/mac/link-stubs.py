"""Writes the small text files the linker needs to know where the Mac's system libraries live.

They hold names and places only, nothing made by Apple. Usage: link-stubs.py FOLDER
"""
import os
import re
import sys

import ziglang

# Framework name -> the version letter in its path on a Mac.
FRAMEWORKS = {
    "AppKit": "C", "ApplicationServices": "A", "Carbon": "A", "Cocoa": "A", "ColorSync": "A",
    "CoreData": "A", "CoreFoundation": "A", "CoreGraphics": "A", "CoreImage": "A", "CoreServices": "A",
    "CoreText": "A", "CoreVideo": "A", "Foundation": "C", "IOKit": "A", "IOSurface": "A", "Metal": "A",
    "OpenGL": "A", "QuartzCore": "A", "Security": "B", "UniformTypeIdentifiers": "A",
}
STUB = """--- !tapi-tbd
tbd-version:     4
targets:         [ x86_64-macos, arm64-macos ]
install-name:    '{place}'
current-version: 1.0
compatibility-version: 1.0
...
"""


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


root = sys.argv[1]
for name, version in FRAMEWORKS.items():
    folder = f"/System/Library/Frameworks/{name}.framework"
    write(f"{root}{folder}/{name}.tbd", STUB.format(place=f"{folder}/Versions/{version}/{name}"))
write(f"{root}/usr/lib/libobjc.tbd", STUB.format(place="/usr/lib/libobjc.A.dylib"))
write(f"{root}/usr/lib/libc++.tbd", STUB.format(place="/usr/lib/libc++.1.dylib"))
write(f"{root}/usr/lib/libiconv.tbd", STUB.format(place="/usr/lib/libiconv.2.dylib"))

with open(os.path.join(os.path.dirname(ziglang.__file__), "lib/libc/darwin/libSystem.tbd")) as f:
    system = f.read()
# The linker does not know this newest processor type yet.
system = re.sub(r",\s*arm64e\.x1-[a-z]+", "", system)
system = re.sub(r"arm64e\.x1-[a-z]+\s*,\s*", "", system)
for name in ("System", "c", "m", "pthread", "dl"):
    write(f"{root}/usr/lib/lib{name}.tbd", system)
