#!/usr/bin/env bash
# [INPUT]: A built Linux executable at an absolute or relative path, repository icon, prefix, XDG_DATA_HOME and optional desktop shortcut.
# [OUTPUT]: User-local executable, desktop entry, application icon and optional desktop shortcut.
# [POS]: Install an existing build without root privileges or build dependencies.
# [PROTOCOL]: Update this header and check AGENTS.md when changing this file.
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
prefix="${HOME}/.local"
binary="$root/target/release/oh-my-scene"
shortcut=false

usage() {
  cat <<'EOF'
Usage: bash tools/install-linux.sh [--prefix DIR] [--binary FILE] [--desktop]

Install a built Linux desktop application for the current user.
  --prefix DIR   Install the executable under DIR/bin (default: ~/.local).
  --binary FILE  Executable to install (default: target/release/oh-my-scene).
  --desktop      Also add an executable shortcut to the XDG desktop directory.
  --help         Show this help.

Desktop entry and icon use ${XDG_DATA_HOME:-$HOME/.local/share}.
Build first with npm ci && npm run build. No sudo is required to install.
EOF
}

while (($#)); do
  case "$1" in
    --prefix|--binary)
      if (($# < 2)) || [[ -z $2 ]]; then
        echo "Missing value for $1" >&2
        exit 2
      fi
      if [[ $1 == --prefix ]]; then prefix=$2; else binary=$2; fi
      shift 2
      ;;
    --desktop) shortcut=true; shift ;;
    --help|-h) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

[[ $(uname -s) == Linux ]] || { echo 'This installer requires Linux.' >&2; exit 1; }
binary=$(realpath -m -- "$binary")
[[ -f $binary && -x $binary ]] || {
  echo "Executable not found: $binary. Run npm ci && npm run build first." >&2
  exit 1
}
"$binary" --version
prefix=$(realpath -m -- "$prefix")
# GLib checks the Exec program before expanding %% field-code escapes.
[[ $prefix != *%* ]] || { echo 'Install prefix must not contain a percent sign.' >&2; exit 2; }
data_home=${XDG_DATA_HOME:-$HOME/.local/share}
[[ $data_home == /* ]] || { echo 'XDG_DATA_HOME must be an absolute path.' >&2; exit 2; }
destination="$prefix/bin/oh-my-scene"
desktop="$data_home/applications/studio.openbrf.oh-my-scene.desktop"
icon="$data_home/icons/hicolor/512x512/apps/studio.openbrf.oh-my-scene.png"
desktop_dir=''
if $shortcut; then
  if command -v xdg-user-dir >/dev/null 2>&1; then
    desktop_dir=$(xdg-user-dir DESKTOP)
  else
    desktop_dir="$HOME/Desktop"
  fi
  [[ -n $desktop_dir && $desktop_dir == /* && $(realpath -m -- "$desktop_dir") != "$(realpath -m -- "$HOME")" ]] || {
    echo 'Desktop directory is disabled or invalid; install without --desktop.' >&2
    exit 2
  }
fi

# Desktop entry strings escape backslashes and whitespace control characters.
desktop_string() {
  local value=$1
  value=${value//\\/\\\\}
  value=${value//$'\n'/\\n}
  value=${value//$'\r'/\\r}
  value=${value//$'\t'/\\t}
  printf '%s' "$value"
}

# Exec has an additional quoting layer and uses percent signs for field codes.
exec_path=$destination
exec_path=${exec_path//\\/\\\\}
exec_path=${exec_path//\"/\\\"}
exec_path=${exec_path//\$/\\\$}
exec_path=${exec_path//\`/\\\`}
exec_path=${exec_path//%/%%}

install -d -- "$prefix/bin" "$(dirname -- "$desktop")" "$(dirname -- "$icon")"
temporary=$(mktemp "$prefix/bin/.oh-my-scene.XXXXXX")
trap 'rm -f -- "$temporary"' EXIT
install -m 755 -- "$binary" "$temporary"
mv -f -- "$temporary" "$destination"
install -m 644 -- "$root/icons/icon.png" "$icon"
cat > "$desktop" <<EOF
[Desktop Entry]
Type=Application
Name=oh-my-scene
Comment=Warband scene drafts and 3D preview
Exec="$(desktop_string "$exec_path")"
TryExec=$(desktop_string "$destination")
Icon=studio.openbrf.oh-my-scene
Terminal=false
Categories=Graphics;3DGraphics;
EOF
chmod 644 "$desktop"
if $shortcut; then
  install -d -- "$desktop_dir"
  install -m 755 -- "$desktop" "$desktop_dir/oh-my-scene.desktop"
  printf 'Desktop shortcut: %s\n' "$desktop_dir/oh-my-scene.desktop"
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$data_home/applications"
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$data_home/icons/hicolor" >/dev/null
fi
"$destination" --version
printf 'Installed executable: %s\nDesktop entry: %s\n' "$destination" "$desktop"
case ":$PATH:" in
  *":$prefix/bin:"*) ;;
  *) printf 'Add this directory to PATH to use the CLI: %s\n' "$prefix/bin" ;;
esac
