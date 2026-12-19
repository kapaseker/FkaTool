#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

desktop-file-validate packaging/linux/fkatool.desktop
cargo build --release
cargo deb --no-build
