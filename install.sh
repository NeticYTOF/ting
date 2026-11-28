#!/usr/bin/env bash
# ting installer — builds from source into ~/.local/bin (or /usr/local/bin
# when run as root), and drops a launcher so the app shows up in menus.
# Friendly by default: explains every step, never fights over versus sudo.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
need() { command -v "$1" >/dev/null 2>&1 || { echo "missing: $1 — $2" >&2; exit 1; }; }

need cargo "install Rust from https://rustup.rs and try again"
need cc   "install a C toolchain (apt: sudo apt install build-essential)"

echo "· building ting (release) — this takes a minute"
(cd "$here" && cargo build --release)

if [ "$(id -u)" -eq 0 ]; then
    bindir="/usr/local/bin"
else
    bindir="${HOME}/.local/bin"
fi
mkdir -p "$bindir"

install -m 0755 "$here/target/release/ting"     "$bindir/ting"
install -m 0755 "$here/target/release/ting-art" "$bindir/ting-art"

# Menu launcher with a gentle description, only for user installs.
if [ "$bindir" = "${HOME}/.local/bin" ]; then
    apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
    mkdir -p "$apps"
    cat > "$apps/ting.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=ting
Comment=Some "ting" to listen to music
TryExec=ting
Exec=ting
Terminal=true
Categories=Audio;AudioVideo;Player;
Keywords=audio;player;music;terminal;
EOF
    echo "· added a menu entry for ting"
fi

echo
echo "installed:"
echo "  $bindir/ting"
echo "  $bindir/ting-art"
case ":$PATH:" in
    *":$bindir:"*) ;;
    *) echo && echo "note: $bindir is not on your PATH yet"
       echo "      add this line to your shell profile, then open a new terminal:"
       echo "        export PATH=\"$bindir:\$PATH\"" ;;
esac
echo
echo "first run: open a terminal, type ting, press ENTER — enjoy."
