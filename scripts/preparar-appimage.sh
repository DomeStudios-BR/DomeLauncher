#!/usr/bin/env bash
set -euo pipefail

appimage=$(realpath "$1")
versao=$2
icones=$(realpath "$(dirname "${BASH_SOURCE[0]}")/../src-tauri/icons")
temporario=$(mktemp -d)
trap 'rm -rf -- "$temporario"' EXIT

cd "$temporario"
offset=$("$appimage" --appimage-offset)
[[ "$offset" =~ ^[1-9][0-9]*$ ]]
"$appimage" --appimage-extract >/dev/null

# O Mesa do sistema precisa da libwayland-client instalada na distribuição.
# Uma cópia antiga do AppImage pode impedir o EGL de inicializar.
find squashfs-root/usr/lib -name 'libwayland-client.so*' -delete

desktop=(squashfs-root/*.desktop)
[[ ${#desktop[@]} -eq 1 && -f "${desktop[0]}" ]]
sed -i '/^X-AppImage-Version=/d' "$(realpath "${desktop[0]}")"
printf 'X-AppImage-Version=%s\n' "$versao" >> "${desktop[0]}"

# A integração do desktop lê tanto o ícone na raiz quanto as variantes em hicolor.
install -m 644 "$icones/icon.png" "$(realpath squashfs-root/.DirIcon)"
hicolor=squashfs-root/usr/share/icons/hicolor
install -m 644 "$icones/32x32.png" "$hicolor/32x32/apps/dome-launcher.png"
install -m 644 "$icones/128x128.png" "$hicolor/128x128/apps/dome-launcher.png"
install -m 644 "$icones/128x128@2x.png" "$hicolor/256x256@2/apps/dome-launcher.png"
install -m 644 "$icones/icon.png" "$hicolor/512x512/apps/dome-launcher.png"

# Reuse o runtime Type 2 do próprio Tauri e substitua seu SquashFS.
head -c "$offset" "$appimage" > Dome.AppImage
mksquashfs squashfs-root filesystem.squashfs -noappend -all-root -comp zstd -processors 2
cat filesystem.squashfs >> Dome.AppImage
chmod +x Dome.AppImage

# Confira o pacote reconstruído antes de substituir o original.
[[ $(./Dome.AppImage --appimage-offset) == "$offset" ]]
mkdir conferir
cd conferir
../Dome.AppImage --appimage-extract >/dev/null
[[ -x squashfs-root/AppRun ]]
cmp "$icones/icon.png" squashfs-root/.DirIcon
cmp "$icones/128x128@2x.png" squashfs-root/dome-launcher.png
[[ -z $(find squashfs-root/usr/lib -name 'libwayland-client.so*' -print -quit) ]]
desktop=(squashfs-root/*.desktop)
rg --fixed-strings --line-regexp "X-AppImage-Version=$versao" "${desktop[0]}"
mv -f ../Dome.AppImage "$appimage"
