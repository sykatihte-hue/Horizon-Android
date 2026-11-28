#!/usr/bin/env bash
set -euo pipefail

source=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
shift 2

commit=$(git -C "$source" rev-parse HEAD)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir "$work/source"
git -C "$source" archive --format=tar HEAD | tar -x -C "$work/source"
find "$work/source" -type l -delete
echo "$commit" > "$work/source/.horizon-revision"

# Разрешаем unsafe-код для static Mutex в модуле мода
sed -i '/forbid(unsafe_code)/d' "$work/source/crates/horizon-client/src/lib.rs"

# Вшиваем модуль vr_hands в horizon-client
python3 - "$source" "$work/source" << 'PY'
import shutil, sys
from pathlib import Path

src_repo = Path(sys.argv[1])
dst_repo = Path(sys.argv[2])
mod_dir = src_repo / "native-mods/vr_hands/mixins/vr_hands"
game_dir = dst_repo / "crates/horizon-client/src/game"

shutil.copyfile(mod_dir / "runtime.rs", game_dir / "vr_hands.rs")
shutil.copyfile(mod_dir / "native.rs", game_dir / "vr_hands_native.rs")

game_rs = dst_repo / "crates/horizon-client/src/game.rs"
game_txt = game_rs.read_text(encoding="utf-8")
game_txt = "pub mod vr_hands;\npub mod vr_hands_native;\n" + game_txt
game_rs.write_text(game_txt, encoding="utf-8")

hooks_rs = game_dir / "native_hooks.rs"
txt = hooks_rs.read_text(encoding="utf-8")

# Хук 1: отрисовка двух крутилок и кнопки VR POS в HUD
txt = txt.replace(
    "pub(super) fn native_hud(&mut self, batch: &mut horizon_client::hud::HudBatch) {",
    "pub(super) fn native_hud(&mut self, batch: &mut horizon_client::hud::HudBatch) {\n        super::vr_hands_native::render_hud(self, batch);",
    1
)

# Хук 2: обработка нажатия/перетаскивания крутилок
txt = txt.replace(
    "pub(super) fn native_key(&mut self, key: &str, pressed: bool) {",
    "pub(super) fn native_key(&mut self, key: &str, pressed: bool) {\n        super::vr_hands_native::on_key(self, key, pressed);",
    1
)

# Хук 3: поворот и выдвижение обеих 3D-рук
target_pose = """        scale: &mut f32,
    ) {"""
repl_pose = """        scale: &mut f32,
    ) {
        super::vr_hands_native::apply_hand_pose(hand, x, y, z, pitch, yaw, roll);"""
assert target_pose in txt, "native_render_hand_pose signature not found"
txt = txt.replace(target_pose, repl_pose, 1)

hooks_rs.write_text(txt, encoding="utf-8")
print("VR Hands successfully injected!")
PY

(cd "$work/source" && python3 packaging/android/build_apk.py --profile fast)

cp "$work/source"/target/android/libhorizon_android.so "$out/v0.1.4__vr_hands.so"
cp "$work/source"/target/android/horizon-*-arm64-v8a.apk "$out/"
echo '{"id":"vr_hands","version":"0.1.0"}' > "$out/v0.1.4__vr_hands.json"
