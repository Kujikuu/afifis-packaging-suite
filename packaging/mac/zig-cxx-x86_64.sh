#!/bin/bash
exec "$(dirname "$0")/zig-cxx.sh" x86_64 "$@"
