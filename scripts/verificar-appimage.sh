#!/usr/bin/env bash
set -euo pipefail

appimage=$(realpath "$1")
temporario=$(mktemp -d)
export XDG_CACHE_HOME="$temporario/cache"
export XDG_CONFIG_HOME="$temporario/config"
export XDG_DATA_HOME="$temporario/data"
export APPIMAGE_EXTRACT_AND_RUN=1

"$appimage" >"$temporario/launcher.log" 2>&1 &
launcher=$!
limpar() {
    kill "$launcher" 2>/dev/null || true
    wait "$launcher" 2>/dev/null || true
    rm -rf -- "$temporario"
}
trap limpar EXIT

# Uma janela GTK pode existir mesmo com a WebView vazia. Confira pixels dentro do conteúdo.
for tentativa in {1..30}; do
    if ! kill -0 "$launcher" 2>/dev/null; then
        break
    fi
    if janela=$(xdotool search --onlyvisible --name '^Dome Launcher$' | head -n 1) && [[ -n "$janela" ]]; then
        if cores=$(import -window "$janela" -gravity center -crop '60%x60%+0+0' -format '%k' info:) &&
            [[ "$cores" =~ ^[0-9]+$ ]] && (( cores >= 32 )); then
            exit 0
        fi
    fi
    sleep 1
done

cat "$temporario/launcher.log" >&2
echo 'O AppImage não renderizou a tela inicial.' >&2
exit 1
