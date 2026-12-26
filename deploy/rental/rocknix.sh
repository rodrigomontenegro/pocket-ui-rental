#!/bin/bash
# Run from Ports or an SSH shell. No firmware, configuration or user files in this transaction.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
app=${POCKETUI_INSTALL_ROOT:-}/storage/pocket-ui
mode=install
case ${0##*/} in Restore*) mode=restore;; esac
version=@VERSION@
id=@DIGEST@
report() {
    printf '%s\n' "$1"
    if [[ -z ${POCKETUI_INSTALL_ROOT:-} && ! -t 1 ]] && command -v text_viewer >/dev/null; then
        local tmp
        tmp=$(mktemp -d)
        printf '%s\n' "$1" >"$tmp/message"
        printf '%s\n' '#!/bin/sh' 'cat "$(dirname "$0")/message"' >"$tmp/show.sh"
        chmod 755 "$tmp/show.sh"
        text_viewer -w -f 22 -t 'Pocket UI Rental' -s "$tmp/show.sh" || true
        unlink "$tmp/show.sh"
        unlink "$tmp/message"
        rmdir "$tmp"
    fi
}
stop() { report "$1"; exit 1; }
[[ -L $app/current && -d $app/releases && ! -L $app/releases ]] || stop 'Expected Pocket UI on ROCKNIX.'
cd "$app"
if command -v flock >/dev/null; then
    exec 9<.
    flock -n 9 || stop 'Installer already running.'
fi
[[ ! -e update-pending ]] || stop 'Finish the pending update first.'
old=$(readlink current)
valid_release() {
    [[ $1 =~ ^releases/[0-9][a-zA-Z0-9._-]*$ && ! -L $1 && ! -L $1/pocket-ui && ! -L $1/pocket-core && -x $1/pocket-ui && -x $1/pocket-core ]]
}
valid_release "$old" || stop 'Unknown installation layout.'
[[ $(readlink pocket-ui) == current/pocket-ui && $(readlink pocket-core) == current/pocket-core ]] || stop 'Unexpected launcher links.'
version_ok() {
    [[ $("$1/pocket-ui" --version) == "pocket-ui $version" && $("$1/pocket-core" --version) == "pocket-core $version" ]]
}
digest() { sha256sum "$1" | cut -d ' ' -f 1; }
link_release() {
    local tmp=".${2}.rental.$$"
    ln -s "$1" "$tmp"
    mv -Tf "$tmp" "$2"
    sync
}
if [[ $mode == restore ]]; then
    [[ $old == releases/*-rental-* && -f $old/.rental-original && ! -L $old/.rental-original ]] || stop 'No rental version active.'
    target=$(cat "$old/.rental-original")
    valid_release "$target" && version_ok "$target" || stop 'Original version unavailable.'
    link_release "$target" current
    if [[ $(readlink known-good) == "$old" ]]; then link_release "$target" known-good; fi
    report 'Original restored. Restart ROCKNIX. / Original restaurado. Reinicia ROCKNIX.'
    exit 0
fi
version_ok "$old" || stop "Requires Pocket UI $version. / Requiere Pocket UI $version."
[[ $(digest "$old/pocket-ui") != "$id" ]] || stop 'Already installed. / Ya instalado.'
payload="$here/pocket-ui-rental/frontend"
[[ -f $payload && $(digest "$payload") == "$id" ]] || stop 'Missing or damaged package. / Paquete incompleto.'
[[ ! -e $old/.frontend-new && ! -L $old/.frontend-new && ! -L $old/.rental-original ]] || stop 'Unexpected release contents.'
# A new directory per install keeps the previous release intact, even across power loss.
stage=$(mktemp -d "releases/$version-rental-XXXXXXXX")
trap 'report "Installation interrupted. Check free space and restart ROCKNIX."' ERR
cp -a "$old/." "$stage/"
chmod 755 "$stage"
cp "$payload" "$stage/.frontend-new"
chmod 755 "$stage/.frontend-new"
mv -Tf "$stage/.frontend-new" "$stage/pocket-ui"
original=$old
if [[ -f $old/.rental-original ]]; then
    original=$(cat "$old/.rental-original")
    valid_release "$original" && version_ok "$original" || stop 'Original version unavailable.'
fi
printf '%s\n' "$original" >"$stage/.rental-original"
sync
[[ $(digest "$stage/pocket-ui") == "$id" ]] && version_ok "$stage" || stop 'Verification failed. Original still active.'
[[ $(readlink current) == "$old" && ! -e update-pending ]] || stop 'Version changed during installation.'
link_release "$original" previous
link_release "$stage" current
report 'Installed. Restart ROCKNIX. / Instalado. Reinicia ROCKNIX.'
