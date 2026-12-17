#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -f Cargo.toml ]; then
    cargo build --locked --release
    binary="${CARGO_TARGET_DIR:-target}/release/fuguhub"
else
    binary=./fuguhub
    "$binary" --version
fi
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
mkdir -p "$apps" "$bin"
install -m 755 "$binary" "$bin/fuguhub.new"
mv -f "$bin/fuguhub.new" "$bin/fuguhub"
cat > "$apps/local.FuguHub.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=FuguHub
GenericName=Clipboard and character picker
GenericName[ru]=Буфер обмена и панель символов
Exec="$bin/fuguhub" --toggle
Icon=edit-paste
Terminal=false
Categories=Utility;
Keywords=Clipboard;Emoji;Wayland;Symbols;Kaomoji;
Keywords[ru]=Буфер;Эмодзи;Символы;Каомодзи;Wayland;
Actions=Emoji;Symbols;Settings;Quit;

[Desktop Action Emoji]
Name=Emoji
Name[ru]=Эмодзи
Exec="$bin/fuguhub" --emoji

[Desktop Action Symbols]
Name=Symbols
Name[ru]=Символы
Exec="$bin/fuguhub" --symbols

[Desktop Action Settings]
Name=Settings
Name[ru]=Настройки
Exec="$bin/fuguhub" --settings

[Desktop Action Quit]
Name=Quit FuguHub
Name[ru]=Завершить FuguHub
Exec="$bin/fuguhub" --quit
EOF
cat > "$apps/local.FuguHub.Panel.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=FuguHub
Exec="$bin/fuguhub" --panel
Icon=edit-paste-symbolic
NoDisplay=true
X-CosmicApplet=true
X-HostWaylandDisplay=true
EOF
doc="${XDG_DATA_HOME:-$HOME/.local/share}/doc/fuguhub"
mkdir -p "$doc/data"
install -m 644 LICENSE README.md THIRD_PARTY_NOTICES.md "$doc/"
install -m 644 data/*LICENSE.txt "$doc/data/"
if [ -f DEPENDENCIES.txt ]; then
    install -m 644 DEPENDENCIES.txt "$doc/"
fi
mkdir -p "$doc/docs"
install -m 644 docs/*.png "$doc/docs/"
printf '%s\n' "FuguHub installed in $bin"
