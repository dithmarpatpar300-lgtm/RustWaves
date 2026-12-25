#!/usr/bin/env bash
# Arma el .deb y el .tar.gz de Linux en dist/ y anota sus huellas. No instala nada.
# Se corre en Ubuntu 22.04, para que sirva tambien en sistemas mas nuevos.
#   ./scripts/empaquetar-linux.sh             # compila y arma
#   ./scripts/empaquetar-linux.sh --simular   # dice lo que haria
set -euo pipefail

raiz="$(cd "$(dirname "$0")/.." && pwd)"
dist="$raiz/dist"
objetivo="${CARGO_TARGET_DIR:-$raiz/target/linux}"
version="$(grep -m1 '^version = ' "$raiz/Cargo.toml" | cut -d'"' -f2)"
[ -n "$version" ] || { echo 'no se encontro la version en Cargo.toml' >&2; exit 1; }
deb="RustWaves-linux-x64.deb"
tar="RustWaves-linux-x64.tar.gz"

if [ "${1:-}" = "--simular" ]; then
    echo "Version $version. Haria:"
    echo ' 1. Compilar rustwaves (release).'
    echo " 2. Armar $deb y $tar en $dist, y sumar sus huellas a SHA256SUMS.txt."
    exit 0
fi

export PATH="$HOME/.cargo/bin:$PATH"
# Lo que se reparte nunca lleva la direccion ni las claves de un ensayo.
unset RUSTWAVES_ENSAYO_URL RUSTWAVES_ENSAYO_CLAVES
cd "$raiz"
CARGO_TARGET_DIR="$objetivo" cargo build --release --locked -p pc --bin rustwaves
programa="$objetivo/release/rustwaves"

# El paquete se arma en una carpeta de Linux: en un disco de Windows no hay permisos.
trabajo="$(mktemp -d)"
trap 'rm -rf "$trabajo"' EXIT
umask 022

# Los archivos de texto se copian con fin de linea de Linux.
texto() { sed 's/\r$//' "$1" > "$2"; }

d="$trabajo/deb"
install -Dm755 "$programa" "$d/usr/bin/rustwaves"
for lado in 64 256; do
    install -Dm644 "$raiz/scripts/paquete/linux/rustwaves-$lado.png" \
        "$d/usr/share/icons/hicolor/${lado}x$lado/apps/rustwaves.png"
done
mkdir -p "$d/usr/share/applications" "$d/usr/share/doc/rustwaves" "$d/DEBIAN"
texto "$raiz/scripts/paquete/linux/rustwaves.desktop" "$d/usr/share/applications/rustwaves.desktop"
{ cat "$raiz/LICENSE"; echo; cat "$raiz/THIRD-PARTY-NOTICES.txt"; } | sed 's/\r$//' > "$d/usr/share/doc/rustwaves/copyright"
cat > "$d/DEBIAN/control" <<CONTROL
Package: rustwaves
Version: $version
Architecture: amd64
Maintainer: dithmarpatpar300-lgtm <283518841+dithmarpatpar300-lgtm@users.noreply.github.com>
Installed-Size: $(du -sk "$d/usr" | cut -f1)
Depends: libc6 (>= 2.35), libasound2t64 | libasound2, pulseaudio-utils, xdg-utils, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon-x11-0, libgl1, libegl1
Section: sound
Priority: optional
Homepage: https://github.com/dithmarpatpar300-lgtm/RustWaves
Description: Use your phone as the PC microphone and speaker
 Sound travels encrypted over the local network to a paired Android phone.
CONTROL
mkdir -p "$dist"
dpkg-deb --root-owner-group --build "$d" "$dist/$deb" > /dev/null

t="$trabajo/RustWaves"
install -Dm755 "$programa" "$t/rustwaves"
texto "$raiz/LICENSE" "$t/LICENSE"
texto "$raiz/THIRD-PARTY-NOTICES.txt" "$t/THIRD-PARTY-NOTICES.txt"
texto "$raiz/scripts/paquete/linux/LEEME.txt" "$t/LEEME.txt"
tar -C "$trabajo" --owner=0 --group=0 -czf "$dist/$tar" RustWaves

# Las huellas de Linux se suman a las de Windows y la app.
cd "$dist"
touch SHA256SUMS.txt
{ sed 's/\r$//' SHA256SUMS.txt | grep -v -e '\.deb$' -e 'linux-x64\.tar\.gz$' || true; sha256sum "$deb" "$tar"; } > "$trabajo/huellas"
cp "$trabajo/huellas" SHA256SUMS.txt
ls -l "$deb" "$tar"
