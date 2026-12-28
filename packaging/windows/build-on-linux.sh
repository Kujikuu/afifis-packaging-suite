#!/bin/bash
# Builds the Windows program and its installer on Linux.
# Needs: g++-mingw-w64-x86-64, nsis, the Rust target x86_64-pc-windows-gnu, and Python with cairosvg and pillow.
set -euo pipefail
cd "$(dirname "$0")/../.."
# The film encoder is written in C++. Its library goes into the program, so that no DLL is needed.
gcc=x86_64-w64-mingw32-g++
libs=$(dirname "$($gcc -print-file-name=libstdc++.a)")
export CXXSTDLIB_x86_64_pc_windows_gnu=static=stdc++
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L native=$libs"
python3 packaging/windows/pages.py
cargo build --release -p tayya --target x86_64-pc-windows-gnu
mkdir -p dist/windows
makensis -V2 packaging/windows/setup.nsi
