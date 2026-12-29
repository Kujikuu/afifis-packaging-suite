# Afifi's Packaging Suite

A free program to design packaging: boxes, cartons, bags and display stands. It works on Windows, Mac and
Linux, in English and Arabic. [Read about it and download it](https://afifistudio.com/en/packaging-suite).

![A tea box with its artwork, folded in 3D](docs/3d.png)

Five steps lead from an idea to the files for the printer:

1. **Box size:** take one of more than 2,100 designs and type the size you need. The drawing follows.
2. **Artwork:** put a PDF, Illustrator, SVG or picture file on the box.
3. **3D:** fold the box, put the product inside, and save a picture, a film, a web page or a 3D PDF.
4. **Sheet and cost:** see how many boxes fit on each sheet, and what they cost.
5. **Files:** save what the printer, the die maker and the designer need: PDF, DXF, DWG, CF2, AI, EPS, SVG.

![Choosing a box from the library](docs/library.png)

"All tools" opens the full CAD view, with parametric drawing, nesting, flat and rotary dies, stripping,
counterplates and machine files.

## Build it

You need [Rust](https://rustup.rs) and nothing else on Windows and Mac. On Debian or Ubuntu, also:

    sudo apt install build-essential pkg-config libxkbcommon-x11-0 libxcursor1 libxi6

Then:

    git clone https://github.com/Kujikuu/afifis-packaging-suite
    cd afifis-packaging-suite
    cargo run --release -p tayya

More ways to use it:

    cargo run --release -p tayya -- box.afbox                          # open a project
    cargo run --release -p tayya -- --export out.dxf box.afbox         # export without a window
    cargo test --workspace                                             # all tests

The crates are called `tayya`, the name the program had while it was being made. A build from this repository
shows Arabic in Noto Sans Arabic. The published installers use Somar Sans, which can't be shared: see
[private-fonts](private-fonts/README.md).

## Where things are

| Crate | What it does |
| --- | --- |
| `tayya-geom` | Points, lines, arcs, polygons, and the maths between them |
| `tayya-text` | Letters as outlines, Latin and Arabic |
| `tayya-model` | The project: drawings, styles, parameters, components, relations |
| `tayya-library` | Components and box designs (plain text files in `components/`), boards, sheets |
| `tayya-fold` | Finds the panels, folds and bends them, draws the 3D picture, writes 3D files, films and web pages |
| `tayya-produce` | Sheet layouts, nesting, run planning, cost, flat and rotary dies, stripping, varnish, counterplate, tool path |
| `tayya-io` | Reads and writes DXF, DWG, CF2, SVG, PDF, AI, EPS, HPGL, EMF and pictures; reads G-code and 3D models |
| `tayya-app` | The program itself |

In `tayya-app/src`: `command.rs` lists every command with its icon and shortcut, `tools.rs` says what
each drawing tool asks for, `act.rs` changes the drawing, `canvas.rs` and `view3d.rs` show it,
`panels/` are the tables on the right and `dialogs/` the windows. `ui_tests.rs` uses the whole
program like a person would, without a window.

`simple/` is the easy view that the program starts with: five steps, one file for each. `menus.rs` lists
the menus, for the window and for the bar of a Mac (`mac_menu.rs`).

A project is changed only through `Doc::change`, which also takes care of undo.

## Languages

Texts are written in English in the code and go through `lang::tr` when they are drawn. The Arabic
ones are in `crates/tayya-app/assets/arabic.txt`: a line in English and its translation below it. The
window is laid out from left to right, and `mirror.rs` turns the finished picture around for Arabic.

## Add a box or a part

Write it in one of the text files in `crates/tayya-library/components`. The component editor in the
program shows the result while you type, and explains the words.

## Installers

| System | Run | Needs |
| --- | --- | --- |
| Mac, on a Mac | `packaging/mac/build.sh` | Xcode command line tools |
| Mac, on Linux | `packaging/mac/build-on-linux.sh` | `lld`, `llvm-18`, `rcodesign`, Python with `ziglang ds_store mac_alias cairosvg pillow` |
| Windows, on Linux | `packaging/windows/build-on-linux.sh` | `g++-mingw-w64-x86-64`, `nsis`, Python with `cairosvg pillow` |
| Debian and Ubuntu | `packaging/linux/build.sh` | `dpkg-deb` |

The results are in `dist`. `packaging/licenses.py` writes the list of licences again after a library was added.

## Help with it

Reports, translations, new box designs and code are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says how.

## Licence

Copyright (C) 2026 Ahmed Afifi. The code is free software under the
[GNU General Public License, version 3](LICENSE), without any warranty.

The name and the logo are not part of that licence: see [NAME-AND-LOGO.md](NAME-AND-LOGO.md). Fonts, icons and
libraries by others keep their own licences, listed in [packaging/licenses.txt](packaging/licenses.txt).
Films are made with Cisco's `openh264`. H.264 is covered by patents, so selling a program that makes such films
may need a licence from the patent holders.
