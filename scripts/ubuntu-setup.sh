#!/usr/bin/env bash
# Helper to prepare an isolated local build directory on Ubuntu 22.04 ext4
# (avoiding VMware shared folder symlink/permission issues with dpkg-deb and cargo).
#
# Usage:
#   chmod +x scripts/ubuntu-setup.sh
#   ./scripts/ubuntu-setup.sh

set -euo pipefail

BUILD_ROOT="${HOME}/skeuo-build"
mkdir -p "${BUILD_ROOT}/src" "${BUILD_ROOT}/cargo-target" "${BUILD_ROOT}/out"

echo "Prepared local ext4 build directories:"
echo "  ${BUILD_ROOT}/src           (sync/copy SkeuoProxy here before building)"
echo "  ${BUILD_ROOT}/cargo-target  (set CARGO_TARGET_DIR here)"
echo "  ${BUILD_ROOT}/out           (copy final .deb back to Windows)"
echo ""
echo "Recommended packages on Ubuntu 22.04:"
echo "  sudo apt update && sudo apt install -y git make curl build-essential dpkg-deb python3"
echo ""
echo "Recommended Rust setup (nightly + rust-src for -Zbuild-std):"
echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
echo "  rustup toolchain install nightly --component rust-src"
echo ""
echo "Next: install Theos + iOS 6.1 SDK + ARMv7 Mach-O toolchain (clang/ld64/cctools/ldid),"
echo "then run ./scripts/ubuntu-check.sh to verify."
