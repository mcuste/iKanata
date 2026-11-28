set -eu
app=/Applications/iKanata.app
receipt=io.github.mcuste.ikanata.installer

for path in '/Library/Application Support/iKanata' /Library/PrivilegedHelperTools/iKanata; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        echo 'iKanata runtime cleanup is not complete.' >&2
        exit 1
    fi
done

if [ ! -d "$app" ] || [ -L "$app" ] || [ "$(/usr/bin/stat -f %u:%g "$app")" != 0:0 ]; then
    echo 'The installed iKanata bundle is not a root-owned directory.' >&2
    exit 1
fi
/usr/bin/codesign --verify --deep --strict -R '=identifier "io.github.mcuste.ikanata"' "$app"
receipts=$(/usr/sbin/pkgutil --pkgs)
if printf '%s\n' "$receipts" | /usr/bin/grep -Fxq "$receipt"; then
    /usr/sbin/pkgutil --forget "$receipt"
fi
/bin/rm -rf -- "$app"
if [ -e "$app" ] || [ -L "$app" ]; then
    echo 'The iKanata bundle remains installed.' >&2
    exit 1
fi
