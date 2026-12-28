# The name and the logo

The code of this program is free under the [GNU General Public License, version 3](LICENSE). The name and the
logo are not part of that licence. They stay the property of Ahmed Afifi, all rights reserved:

- the names "Afifi's Packaging Suite" and "Afifi Studio"
- the logo with the letters of عفيفي, in every form

These files show the logo:

- `packaging/icon/logo/` and `packaging/icon/app.svg`
- `crates/tayya-app/assets/logo/` and `crates/tayya-app/assets/icon.png`
- `packaging/linux/app-*.png`, `packaging/mac/app.icns`, `packaging/windows/app.ico`
- `packaging/windows/store/assets/`

The icons of project files (`project.svg`, `project-*.png`, `project.icns`, `project.ico`) show it too.

## What you can do

- Build the program from this repository, use it, and send changes. The name and the logo may stay in
  place for that.
- Say truthfully that your work is based on Afifi's Packaging Suite.

## What you need to change

When you publish a changed version, give it its own name and icon, so nobody takes it for the original:

1. Change the name in `crates/tayya-app/src/brand.rs`, `packaging/` and `crates/tayya-app/assets/arabic.txt`.
2. Replace the files above. `packaging/icon/make.py` makes the icons for every system.

This is an additional term under section 7(e) of the licence, which doesn't take away anything the licence
gives you on the code itself.
