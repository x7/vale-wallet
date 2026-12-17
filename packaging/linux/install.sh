#!/bin/sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
share=${XDG_DATA_HOME:-$HOME/.local/share}

install -Dm755 "$here/vale" "$HOME/.local/bin/vale"
install -Dm644 "$here/vale.desktop" "$share/applications/vale.desktop"
sed -i "s|^Exec=vale|Exec=$HOME/.local/bin/vale|" "$share/applications/vale.desktop"
echo "Vale is in your app menu now."
