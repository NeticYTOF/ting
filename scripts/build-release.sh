#!/usr/bin/env sh
# Build a release bundle of ting and ting-art for Linux.
# Output: target/release binaries plus a tar-ready folder in dist/linux.
set -eu
cd "$(dirname "$0")/.."

echo "Building ting release (Linux)..."
cargo build --release

mkdir -p dist/linux
cp target/release/ting target/release/ting-art dist/linux/

echo "Done. Binaries are in dist/linux."
echo "Install with: sudo install -m 755 dist/linux/ting* /usr/local/bin/"
