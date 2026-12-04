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

# ratata — the download engine. Installed beside ting so links and
# playlists work out of the box; ting also fetches it itself on the
# first download if this step is skipped.
install_ratata() {
    if command -v ratata >/dev/null 2>&1; then
        echo "· ratata already on PATH — keeping it"
        return
    fi
    case "$(uname -s)" in
        Darwin) plat='macos|darwin|apple' ;;
        *)      plat='linux' ;;
    esac
    api="https://api.github.com/repos/NeticYTOF/ratata/releases"
    url=""
    if command -v curl >/dev/null 2>&1; then
        url=$(curl -fsSL -H "User-Agent: ting-install" "$api" 2>/dev/null \
            | grep -o '"browser_download_url": *"[^"]*"' \
            | sed -E 's/.*"(https:[^"]+)"/\1/' \
            | grep -Ei '\.(tar\.gz|zip)$' \
            | grep -Ei "$plat" | head -n 1 || true)
    fi
    if [ -z "$url" ]; then
        echo "! no ratata download found — ting will install it on the first fetch"
        return
    fi
    echo "· fetching ratata (the download engine)"
    tmp="$(mktemp -d)"
    if ! curl -fsSL -o "$tmp/ratata.pkg" "$url" 2>/dev/null; then
        echo "! ratata download failed — ting will retry on the first fetch"
        rm -rf "$tmp"; return
    fi
    if ! tar -xf "$tmp/ratata.pkg" -C "$tmp" 2>/dev/null; then
        echo "! could not unpack ratata — ting will retry on the first fetch"
        rm -rf "$tmp"; return
    fi
    exe="$(find "$tmp" -type f -name ratata 2>/dev/null | head -n 1)"
    if [ -z "$exe" ]; then
        echo "! ratata package had no program — ting will retry on the first fetch"
        rm -rf "$tmp"; return
    fi
    install -m 0755 "$exe" "$bindir/ratata"
    ff="$(find "$tmp" -type f -name ffmpeg 2>/dev/null | head -n 1)"
    if [ -n "$ff" ]; then install -m 0755 "$ff" "$bindir/ffmpeg"; fi
    rm -rf "$tmp"
    echo "· installed ratata (download engine)"
}
install_ratata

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
if [ -f "$bindir/ratata" ]; then echo "  $bindir/ratata  (download engine)"; fi
case ":$PATH:" in
    *":$bindir:"*) ;;
    *) echo && echo "note: $bindir is not on your PATH yet"
       echo "      add this line to your shell profile, then open a new terminal:"
       echo "        export PATH=\"$bindir:\$PATH\"" ;;
esac
echo
echo "first run: open a terminal, type ting, press ENTER — enjoy."
