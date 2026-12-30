#!/usr/bin/env bash
set -euo pipefail

projeto=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$projeto"

# O linuxdeploy precisa que o AppRun do cache seja executável por qualquer usuário.
cache=${XDG_CACHE_HOME:-"$HOME/.cache"}/.cargo-packager/AppImage
mkdir -p "$cache"
apprun="$cache/AppRun-x86_64"
if [[ ! -f "$apprun" ]]; then
    download=$(mktemp "$cache/.AppRun-x86_64.XXXXXX")
    trap 'rm -f -- "$download"' EXIT
    curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
        'https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64' \
        --output "$download"
    printf 'f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f  %s\n' "$download" |
        sha256sum --check --status
    mv -- "$download" "$apprun"
fi
chmod 755 "$apprun"
umask 022

cargo build --release --locked --features oauth-externo
# Apenas os pacotes Linux levam o WebKit em um executável separado.
config=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c '
import json, sys
metadata = json.load(sys.stdin)
pkg = next(p for p in metadata["packages"] if p["name"] == "dome-launcher")
config = pkg["metadata"]["packager"]
config.update(name=pkg["name"], version=pkg["version"], authors=pkg["authors"],
              binariesDir=metadata["target_directory"] + "/release")
config["binaries"].append({"path": "dome-oauth", "main": False})
print(json.dumps(config))
')
NO_STRIP=1 cargo packager --release --config "$config" --formats deb,appimage
