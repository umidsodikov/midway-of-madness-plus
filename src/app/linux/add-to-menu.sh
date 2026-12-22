#!/bin/sh
# Puts Midway of Madness Plus into the program menu. Run it again after moving the folder. To undo: ./add-to-menu.sh remove
here=$(cd "$(dirname "$0")" && pwd)
menu="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
file="$menu/midway-of-madness-plus.desktop"
if [ "$1" = remove ]; then rm -f "$file"; echo "Removed from the menu."; exit; fi
mkdir -p "$menu"
cat > "$file" <<END
[Desktop Entry]
Type=Application
Name=Midway of Madness Plus
Comment=Live helper for Dota 2's Midway of Madness
Exec="$here/midway-of-madness-plus"
Path=$here
Icon=$here/logo.png
Categories=Game;
END
echo "Added to the menu."
