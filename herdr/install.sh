#!/bin/sh
# Install the FireSpecs Plans panel (herdr/mods/firespecs-plans) into herdr-app and use it in a
# layout in place of the `plans` mod.
#
#   herdr/install.sh [layout]      default layout: mine-plans
#
# - Copies the mod to $HERDR_APP_HOME/mods/firespecs-plans (default ~/.config/herdr-app).
# - In layouts/<layout>.json, the block `"mod": "plans"` becomes `"mod": "firespecs-plans"`.
#   The layout is backed up once to <layout>.json.bak-firespecs before the first change.
# - Runs `herdr-app check` on the installed mod.
# Running it again updates the mod and leaves an already switched layout as it is.
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
home=${HERDR_APP_HOME:-"$HOME/.config/herdr-app"}
layout=${1:-mine-plans}
src="$here/mods/firespecs-plans"
dest="$home/mods/firespecs-plans"
file="$home/layouts/$layout.json"

[ -d "$src" ] || { echo "error: $src not found" >&2; exit 2; }
[ -f "$file" ] || { echo "error: layout $file not found" >&2; exit 2; }

mkdir -p "$home/mods"
tmp="$dest.installing"
rm -rf "$tmp"
mkdir "$tmp"
for f in main.js mod.json jsconfig.json plans.svg; do cp "$src/$f" "$tmp/$f"; done
# Keep the type file herdr generated for the editor, if any.
[ -f "$dest/gpui-kit.d.ts" ] && cp "$dest/gpui-kit.d.ts" "$tmp/"
rm -rf "$dest"
mv "$tmp" "$dest"
echo "installed  $dest"

old='"mod": "plans"'
new='"mod": "firespecs-plans"'
if grep -q "$new" "$file"; then
  echo "kept       $file (already uses firespecs-plans)"
else
  count=$(grep -c "$old" "$file" || true)
  if [ "$count" != 1 ]; then
    echo "error: expected one $old block in $file, found $count; edit it by hand" >&2
    exit 2
  fi
  [ -f "$file.bak-firespecs" ] || cp "$file" "$file.bak-firespecs"
  sed "s/$old/$new/" "$file" > "$file.tmp" && mv "$file.tmp" "$file"
  echo "switched   $file (backup: $file.bak-firespecs)"
fi

herdr-app check "$dest"
echo "done. Reload the layout: herdr-app do layout.switch --name $layout"
