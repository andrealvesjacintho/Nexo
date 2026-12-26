#!/usr/bin/env bash
# Reaproveita o mesmo ELF do pacote Debian e registra apenas as permissões necessárias.
set -euo pipefail
cd "$(dirname "$0")/.."
id=io.github.andrealvesjacintho.Nexo
v=$(awk -F'"' '/^version = / {print $2;exit}' linux/Cargo.toml)
deb="builds/Nexo-$v-amd64.deb"
test "$(dpkg-deb -f "$deb" Package)" = nexo
test "$(dpkg-deb -f "$deb" Version)" = "$v"
test "$(dpkg-deb -f "$deb" Architecture)" = amd64
runtime=${NEXO_GNOME:-50}
[[ $runtime =~ ^[0-9]+$ ]]
pasta=$(mktemp -d builds/flatpak.XXXXXXXX)
dpkg-deb -x "$deb" "$pasta/origem"
mkdir -p "$pasta/app"
cp -a "$pasta/origem/usr" "$pasta/app/files"
cat > "$pasta/app/metadata" <<EOF
[Application]
name=$id
runtime=org.gnome.Platform/x86_64/$runtime
sdk=org.gnome.Sdk/x86_64/$runtime
EOF
flatpak build-finish --command=nexo --share=ipc --socket=wayland --socket=fallback-x11 --device=dri \
  --filesystem=xdg-run/discord-ipc-0 --filesystem=xdg-run/app/com.discordapp.Discord/discord-ipc-0 "$pasta/app"
flatpak build-export "$pasta/repo" "$pasta/app" stable
bundle="builds/Nexo-$v-x86_64.flatpak"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo "$pasta/repo" "$bundle" "$id" stable
sha256sum "$bundle" "$pasta/app/files/bin/nexo"
