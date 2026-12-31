#!/usr/bin/env bash
# Fail if the release .fap's resident footprint (text+data+bss) exceeds the
# RAM budget. The .fap file size overstates RAM use, so this measures the
# ELF sections with llvm-size from the pinned toolchain's llvm-tools
# component (install it with `rustup component add llvm-tools`).
#
# Usage: scripts/check-ram-budget.sh <path/to/app.fap> [budget_bytes]
# The budget can also come from RAM_BUDGET_BYTES. Default: 90000.
#
# Why 90,000 B: the Flipper refuses to load the app, or runs out of memory,
# somewhere around 94-103 KB loaded footprint, and the 8 KiB app stack comes
# on top of this number. 90,000 B keeps a margin below the low end.
set -euo pipefail

fap="${1:?usage: $0 <path/to/app.fap> [budget_bytes]}"
budget="${2:-${RAM_BUDGET_BYTES:-90000}}"

if [ ! -f "$fap" ]; then
  echo "error: $fap not found (build with: cargo build --release)" >&2
  exit 2
fi

sysroot="$(rustc --print sysroot)"
host="$(rustc -vV | sed -n 's/^host: //p')"
size_tool="$sysroot/lib/rustlib/$host/bin/llvm-size"
if [ ! -x "$size_tool" ]; then
  if command -v arm-none-eabi-size >/dev/null 2>&1; then
    size_tool="$(command -v arm-none-eabi-size)"
  else
    echo "error: llvm-size not found; run: rustup component add llvm-tools" >&2
    exit 2
  fi
fi

# Berkeley format: text data bss dec hex filename
read -r text data bss dec _ < <("$size_tool" "$fap" | awk 'NR==2')
headroom=$((budget - dec))

echo "resident footprint: ${dec} B (text ${text} + data ${data} + bss ${bss})"
echo "RAM budget:         ${budget} B"
if [ "$dec" -gt "$budget" ]; then
  echo "::error::Resident footprint ${dec} B exceeds the ${budget} B RAM budget by $((-headroom)) B. The Flipper may refuse to load the app or run out of memory." >&2
  exit 1
fi
echo "headroom:           ${headroom} B"
