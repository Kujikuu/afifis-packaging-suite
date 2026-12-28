#!/bin/bash
# C++ compiler for the Mac on other systems: the one inside Python's ziglang package.
# Usage: zig-cxx.sh aarch64|x86_64 arguments. Leaves out what only Apple's own compiler knows.
cpu=$1; shift
args=()
skip=
for x in "$@"; do
  if [ -n "$skip" ]; then skip=; continue; fi
  case "$x" in
    --target=*|-mmacosx-version-min=*) ;;
    -target|-arch|-isysroot) skip=1 ;;
    *) args+=("$x") ;;
  esac
done
exec python3 -m ziglang c++ -target "$cpu-macos.11.0" -fno-sanitize=all "${args[@]}"
