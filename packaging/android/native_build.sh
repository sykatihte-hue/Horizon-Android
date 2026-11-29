#!/usr/bin/env bash
set -euo pipefail

source=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
mod=$(cd "$3" && pwd)
shift 3

commit=$(git -C "$source" rev-parse HEAD)

# Фиксированный путь сборки, чтобы cargo переиспользовал кэш крейтов.
if [ -n "${NATIVE_CACHE:-}" ]; then
  mkdir -p "$NATIVE_CACHE/target"
  work="$NATIVE_CACHE/work"
  rm -rf "$work"
  mkdir -p "$work"
else
  work=$(mktemp -d)
fi
trap 'rm -rf "$work"' EXIT

mkdir "$work/source"
git -C "$source" archive --format=tar HEAD | tar -x -C "$work/source"
find "$work/source" -type l -delete
echo "$commit" > "$work/source/.horizon-revision"

sed -i '/forbid(unsafe_code)/d' "$work/source/crates/horizon-client/src/lib.rs"

python3 - "$mod" "$work/source" << 'PY'
import re, shutil, sys
from pathlib import Path

mod_dir = Path(sys.argv[1])
dst_repo = Path(sys.argv[2])
game_dir = dst_repo / "crates/horizon-client/src/game"


def inject(txt, pattern, line, what):
    new, n = re.subn(pattern, lambda m: m.group(0) + "\n" + line, txt, count=1, flags=re.S)
    assert n == 1, f"anchor not found: {what}"
    return new


shutil.copyfile(mod_dir / "runtime.rs", game_dir / "vr_hands.rs")

native_txt = (mod_dir / "native.rs").read_text(encoding="utf-8")
native_txt = native_txt.replace("use crate::Game;", "use crate::game::Game;")
(game_dir / "vr_hands_native.rs").write_text(native_txt, encoding="utf-8")

game_rs = dst_repo / "crates/horizon-client/src/game.rs"
game_txt = game_rs.read_text(encoding="utf-8")
game_txt += "\npub mod vr_hands;\npub mod vr_hands_native;\n"
game_rs.write_text(game_txt, encoding="utf-8")

hooks_rs = game_dir / "native_hooks.rs"
txt = hooks_rs.read_text(encoding="utf-8")
txt = inject(
    txt,
    r"pub\(super\) fn native_hud\([^)]*\) \{",
    "        super::vr_hands_native::render_hud(self, batch);",
    "native_hud",
)
txt = inject(
    txt,
    r"pub\(super\) fn native_key\([^)]*\) \{",
    "        super::vr_hands_native::on_key(self, key, pressed);",
    "native_key",
)
txt = inject(
    txt,
    r"pub\(super\) fn native_render_hand_pose\([^)]*\) \{",
    "        super::vr_hands_native::apply_hand_pose(hand, x, y, z, pitch, yaw, roll);",
    "native_render_hand_pose",
)
hooks_rs.write_text(txt, encoding="utf-8")
print("VR Hands successfully injected!")
PY

# В манифесте из тега может не быть package: build_apk.py подставит туда id приложения.
manifest="$work/source/packaging/android/AndroidManifest.xml"
if ! grep -qE '(^|[[:space:]])package=' "$manifest"; then
  sed -i '0,/<manifest/s//<manifest package="@APPLICATION_ID@"/' "$manifest"
  echo ">>> package attribute added to AndroidManifest.xml"
fi

# build_apk.py ждёт target/ в корне исходников: подсовываем кэш симлинком.
if [ -n "${NATIVE_CACHE:-}" ]; then
  ln -s "$NATIVE_CACHE/target" "$work/source/target"
fi
mkdir -p "$work/source/target/android"
rm -f "$work/source/target/android/"*.apk

(
  cd "$work/source"
  rustup target add aarch64-linux-android
  echo ">>> Building APK..."
  python3 packaging/android/build_apk.py --profile fast --dev
)

t="$work/source/target/android"
[ -f "$t/libhorizon_android.so" ] || { echo "libhorizon_android.so not found" >&2; exit 1; }
cp "$t/libhorizon_android.so" "$out/"
cp "$t"/horizon-*-arm64-v8a.apk "$out/"

sha=$(sha256sum "$out/libhorizon_android.so" | cut -d' ' -f1)
echo "{\"id\":\"vr_hands\",\"version\":\"0.1.0\",\"sha256\":\"$sha\"}" > "$out/build.json"
