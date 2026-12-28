#!/usr/bin/env python3
"""Writes licenses.txt: the program, the fonts and icons from licenses-fonts.txt, then every library in it,
and the licence of the program at the end.

Run it after a library was added: python3 packaging/licenses.py
It stops when a library has a licence that asks for more than its name and text."""
import collections, glob, hashlib, json, os, re, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
targets = ["aarch64-apple-darwin", "x86_64-pc-windows-gnu", "x86_64-unknown-linux-gnu"]
FINE = {"MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD", "Unlicense", "CC0-1.0",
        "BSL-1.0", "Unicode-3.0", "MIT-0", "MPL-2.0", "OFL-1.1", "bzip2-1.0.6", "NCSA", "LicenseRef-UFL-1.0"}

found = {}
for t in targets:
    m = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--filter-platform", t], cwd=here + "/.."))
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    todo = [p["id"] for p in m["packages"] if p["name"] == "tayya"]
    seen = set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        # Only what ends up in the program, not what builds or tests it.
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    found.update({p["id"]: p for p in m["packages"] if p["id"] in seen and p["source"]})

def allowed(text):
    """True when one of the choices has only fine parts."""
    return any(all(part.strip(" ()") in FINE for part in re.split(r" AND |\) AND \(", choice)) for choice in re.split(r" OR |/", text.replace("(", "").replace(")", "")))

wrong = [f'{p["name"]}: {p["license"]}' for p in found.values() if not allowed(p["license"] or "none")]
if wrong:
    sys.exit("Look at these licences first:\n" + "\n".join(wrong))

groups = collections.defaultdict(list)
texts, bare = {}, []
for p in sorted(found.values(), key=lambda p: p["name"]):
    folder = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in glob.glob(folder + "/*") if re.match(r"(LICEN[SC]E|COPYING|NOTICE|UNLICENSE)", os.path.basename(f), re.I) and os.path.isfile(f))
    if not files:
        bare.append(p)
    for f in files:
        text = open(f, encoding="utf-8", errors="replace").read().strip()
        key = hashlib.sha1(re.sub(r"\s+", " ", text).encode()).hexdigest()
        texts[key] = text
        groups[key].append(f'{p["name"]} {p["version"]}')

out = open(here + "/licenses-fonts.txt", encoding="utf-8").read().rstrip() + "\n\n"
out += "==== Libraries without a licence file of their own ====\n\n" + "".join(f'{p["name"]} {p["version"]}, {p["license"]}, {p["repository"] or ""}\n' for p in bare)
for key, names in sorted(groups.items(), key=lambda g: g[1][0]):
    out += f'\n==== {", ".join(names)} ====\n\n{texts[key]}\n'
out += "\n==== GNU General Public License, version 3 ====\n\n" + open(here + "/../LICENSE", encoding="utf-8").read()
open(here + "/licenses.txt", "w", encoding="utf-8").write(out)
print(len(found), "libraries,", len(texts), "texts,", len(bare), "without a file,", len(out) // 1024, "KB")
