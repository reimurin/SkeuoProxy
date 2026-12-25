#!/usr/bin/env bash
# Read-only environment check for the VMware Ubuntu 22.04 build host.
set -u

echo "=== Host Info ==="
uname -srm
if command -v lsb_release >/dev/null 2>&1; then
    lsb_release -ds
fi
df -h "$HOME"

echo ""
echo "=== Toolchain Check ==="
for cmd in git make curl clang dpkg-deb ldid rustup cargo python3; do
    if command -v "$cmd" >/dev/null 2>&1; then
        printf "  [OK] %-10s -> %s\n" "$cmd" "$(command -v "$cmd")"
    else
        printf "  [--] %-10s -> not found\n" "$cmd"
    fi
done

echo ""
echo "=== Theos & iOS SDKs ==="
if [ -n "${THEOS:-}" ] && [ -d "$THEOS" ]; then
    echo "  [OK] THEOS=$THEOS"
    if [ -d "$THEOS/sdks" ]; then
        ls -1 "$THEOS/sdks" || true
    fi
else
    echo "  [--] THEOS not configured (check ~/theos)"
    [ -d "$HOME/theos" ] && echo "  [INFO] Found ~/theos (not exported in env)"
fi

echo ""
echo "=== Rust Toolchains ==="
if command -v rustup >/dev/null 2>&1; then
    rustup toolchain list
else
    echo "  [--] rustup not installed"
fi
