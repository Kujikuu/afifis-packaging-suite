#!/bin/bash
exec "$(dirname "$0")/zig-cxx.sh" aarch64 "$@"
