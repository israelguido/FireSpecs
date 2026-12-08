#!/bin/sh
# Install the FireSpecs Plans panel (herdr/mods/firespecs-plans) into herdr-app and use it in a
# layout in place of the `plans` mod.
#
#   herdr/install.sh [layout] [--approve-target background|agent]   default layout: mine-plans
#
# - Copies the mod to $HERDR_APP_HOME/mods/firespecs-plans (default ~/.config/herdr-app).
# - In layouts/<layout>.json, the block `"mod": "plans"` becomes `"mod": "firespecs-plans"`.
#   The layout is backed up once to <layout>.json.bak-firespecs before the first change.
# - Runs `herdr-app check` on the installed mod.
# - With --approve-target, sets the panel block's `approve_target` prop (needs python3):
#   background (default) approves with firespecs in the background; agent sends
#   "aprova o plano <slug>" to the space's agent. Without it, the prop is left as it is.
# Running it again updates the mod and leaves an already switched layout as it is.
set -eu

layout=mine-plans
target=
while [ $# -gt 0 ]; do
  case $1 in
    --approve-target)
      [ $# -ge 2 ] || { echo "error: --approve-target needs background or agent" >&2; exit 2; }
      target=$2; shift 2 ;;
    --approve-target=*) target=${1#*=}; shift ;;
    -*) echo "error: unknown option $1" >&2; exit 2 ;;
    *) layout=$1; shift ;;
  esac
done
case $target in ""|background|agent) ;; *) echo "error: --approve-target must be background or agent, not $target" >&2; exit 2 ;; esac

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
home=${HERDR_APP_HOME:-"$HOME/.config/herdr-app"}
src="$here/mods/firespecs-plans"
dest="$home/mods/firespecs-plans"
file="$home/layouts/$layout.json"

[ -d "$src" ] || { echo "error: $src not found" >&2; exit 2; }
[ -f "$file" ] || { echo "error: layout $file not found" >&2; exit 2; }

mkdir -p "$home/mods"
tmp="$dest.installing"
rm -rf "$tmp"
mkdir "$tmp"
for f in main.js mod.json jsconfig.json plans.svg trash.svg; do cp "$src/$f" "$tmp/$f"; done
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

if [ -n "$target" ]; then
  command -v python3 >/dev/null 2>&1 || { echo "error: --approve-target needs python3" >&2; exit 2; }
  python3 - "$file" "$target" <<'PY'
import json, os, sys
path, target = sys.argv[1], sys.argv[2]
raw = open(path, encoding="utf-8").read()
data = json.loads(raw)
blocks = []
def walk(node):
    if isinstance(node, dict):
        if node.get("mod") == "firespecs-plans":
            blocks.append(node)
        for v in node.values():
            walk(v)
    elif isinstance(node, list):
        for v in node:
            walk(v)
walk(data)
if len(blocks) != 1:
    sys.exit(f"error: expected one firespecs-plans block in {path}, found {len(blocks)}")
props = blocks[0].setdefault("props", {})
if props.get("approve_target") != target:
    props["approve_target"] = target
    out = json.dumps(data, indent=2, ensure_ascii=False) + ("\n" if raw.endswith("\n") else "")
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(out)
    os.replace(tmp, path)
print(f"approve    approve_target = {target} in {path}")
PY
fi

herdr-app check "$dest"
echo "done. Reload the layout: herdr-app do layout.switch --name $layout"
