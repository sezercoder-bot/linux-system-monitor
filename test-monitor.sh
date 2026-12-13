#!/usr/bin/env bash
# Exercise a real sample with deterministic stand-ins for optional system tools.
set -euo pipefail
cd "$(dirname "$0")"
binary=./target/debug/linux-system-monitor
if [[ ! -x $binary ]]; then
    echo "Run cargo build --offline first" >&2
    exit 1
fi
tools=$(mktemp -d)
trap 'rm -rf "$tools"' EXIT
for tool in df nvidia-smi ps; do
    printf '#!/bin/sh\nexit 1\n' > "$tools/$tool"
    chmod +x "$tools/$tool"
done
report=$(PATH="$tools" "$binary")
grep -Eq '^CPU [0-9]+\.[0-9]% +RAM [0-9]+ / [0-9]+ MiB' <<<"$report"
for label in 'NVIDIA metrics' 'Disk data' 'Process data'; do
    grep -Fxq "$label unavailable" <<<"$report"
done
if "$binary" --unknown >/dev/null 2>&1; then
    echo "Unexpected success for invalid option" >&2
    exit 1
fi
echo "Snapshot, optional command failures and CLI validation passed"
