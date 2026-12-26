#!/usr/bin/env bash
# Empacota o binário homologado no ZIP. Não recompila o Nexo em outra plataforma.
set -euo pipefail
cd "$(dirname "$0")/.."
v=$(awk -F'"' '/^version = / {print $2;exit}' codigo/Cargo.toml)
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
test -s Nexo.exe
[[ $(head -c2 Nexo.exe) = MZ ]]
test "$(tr -d '\r\n' < nexo_config.ini)" = pasta_quadros=quadros
mkdir -p builds
printf '%s' 'pasta_quadros=quadros' > builds/nexo_config.ini
makensis -INPUTCHARSET UTF8 -V2 "-DVERSAO=$v" scripts/instalador.nsi
test -s "builds/Nexo-$v-Setup.exe"
sha256sum Nexo.exe "builds/Nexo-$v-Setup.exe"
