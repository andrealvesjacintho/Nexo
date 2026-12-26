#!/usr/bin/env bash
# Compilação nativa. Os ícones e as demonstrações já estão no binário do Nexo.
set -euo pipefail
cd "$(dirname "$0")/.."
v=$(awk -F'"' '/^version = / {print $2;exit}' linux/Cargo.toml)
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
test "$v" = "$(awk -F'"' '/^version = / {print $2;exit}' codigo/Cargo.toml)"
test "$(dpkg --print-architecture)" = amd64
export RUSTFLAGS="--remap-path-prefix=$PWD=/nexo --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/perfil"
cargo build --locked --release --manifest-path linux/Cargo.toml
exe=linux/target/release/nexo
test "$("$exe" --version)" = "Nexo $v"
if grep -aEiq 'C:[\\/]Users[\\/]|/home/runner/|/github/workspace/|Nexo_Dev' "$exe"; then echo "Caminho de desenvolvimento no binário."; exit 1; fi
id=io.github.andrealvesjacintho.Nexo
mkdir -p builds
base=$(mktemp -d builds/deb.XXXXXXXX)
install -d -m755 "$base/DEBIAN" "$base/usr/bin" "$base/usr/share/applications" "$base/usr/share/icons/hicolor/256x256/apps" "$base/usr/share/mime/packages"
chmod 755 "$base"
install -m755 "$exe" "$base/usr/bin/nexo"
install -m644 "linux/$id.desktop" "$base/usr/share/applications/"
install -m644 "linux/$id.xml" "$base/usr/share/mime/packages/"
convert recursos/logo/nexo.png -resize 256x256 -strip "$base/usr/share/icons/hicolor/256x256/apps/$id.png"
cat > "$base/DEBIAN/control" <<EOF
Package: nexo
Version: $v
Architecture: amd64
Maintainer: Nexo <268692553+andrealvesjacintho@users.noreply.github.com>
Section: graphics
Priority: optional
Homepage: https://github.com/andrealvesjacintho/Nexo
Depends: libc6 (>= 2.36), libgcc-s1, libgtk-4-1 (>= 4.8), libgdk-pixbuf-2.0-0, libglib2.0-0 (>= 2.74), libcairo2, libpango-1.0-0, libpangocairo-1.0-0, shared-mime-info
Installed-Size: $(du -sk "$base/usr" | cut -f1)
Description: Quadro infinito pessoal com imagens, notas e conexões
 Organize seus quadros localmente. Aplicativo nativo GTK 4 para Linux.
EOF
deb="builds/Nexo-$v-amd64.deb"
dpkg-deb --root-owner-group -Zxz -z3 --build "$base" "$deb"
sha256sum "$deb" "$exe"
