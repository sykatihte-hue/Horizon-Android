use super::vr_hands::{Stick, VR, VrState};
use crate::game::Game;
use horizon_client::{first_person::Hand, hud::HudBatch};

fn ensure_loaded(game: &Game<'_>, st: &mut VrState) {
    if st.loaded {
        return;
    }
    st.loaded = true;
    if let Some(s) = game.native_setting("vr_hands", "layout") {
        let p: Vec<f32> = s.split(',').filter_map(|v| v.parse().ok()).collect();
        if p.len() == 4 {
            st.left.x = p.clamp(0.05, 0.95);
            st.left.y = p.clamp(0.05, 0.95);
            st.right.x = p.clamp(0.05, 0.95);
            st.right.y = p.clamp(0.05, 0.95);
        }
    }
}

fn save_layout(game: &Game<'_>, st: &VrState) {
    let data = format!(
        "{:.3},{:.3},{:.3},{:.3}",
        st.left.x, st.left.y, st.right.x, st.right.y
    );
    game.native_set_setting("vr_hands", "layout", &data);
}

fn draw_stick(
    game: &Game<'_>,
    batch: &mut HudBatch,
    s: &Stick,
    w: f32,
    h: f32,
    label: &str,
    edit: bool,
) {
    let cx = s.x * w;
    let cy = s.y * h;
    let r = s.radius;
    let bg = if edit { 0x997B4DFF } else { 0x66181A24 };
    let knob_col = if edit { 0xFFFFD54F } else { 0xCC9A7BFF };

    // Внешнее кольцо крутилки
    game.native_fill(batch, [cx - r, cy - r, r * 2.0, r * 2.0], bg);
    game.native_fill(batch, [cx - r, cy - r, r * 2.0, 2.0], 0xAAFFFFFF);
    game.native_fill(batch, [cx - r, cy + r - 2.0, r * 2.0, 2.0], 0xAAFFFFFF);
    game.native_fill(batch, [cx - r, cy - r, 2.0, r * 2.0], 0xAAFFFFFF);
    game.native_fill(batch, [cx + r - 2.0, cy - r, 2.0, r * 2.0], 0xAAFFFFFF);

    // Внутренний стик (смещается по углу руки)
    let kx = cx + (s.yaw / 75.0) * (r * 0.55);
    let ky = cy - (s.pitch / 75.0) * (r * 0.55);
    let kr = 14.0;
    game.native_fill(batch, [kx - kr, ky - kr, kr * 2.0, kr * 2.0], knob_col);
    game.native_text(batch, label, [cx - 10.0, cy - r - 12.0], 0xFFFFFF, true);
}

pub fn render_hud(game: &mut Game<'_>, batch: &mut HudBatch) {
    let [mx, my] = game.native_cursor();
    let (w, h) = (batch.width.max(1.0), batch.height.max(1.0));

    let mut guard = VR.lock().unwrap();
    let st = guard.get_or_insert_with(VrState::default);
    ensure_loaded(game, st);

    // Если зажата крутилка — обновляем её позицию (в Edit Mode) или угол руки
    if let Some(target) = st.active_target {
        let stick = if target == 1 {
            &mut st.left
        } else {
            &mut st.right
        };
        if st.edit_mode {
            stick.x = (mx / w).clamp(0.06, 0.94);
            stick.y = (my / h).clamp(0.08, 0.92);
        } else {
            let cx = stick.x * w;
            let cy = stick.y * h;
            let dx = ((mx - cx) / stick.radius).clamp(-1.0, 1.0);
            let dy = ((my - cy) / stick.radius).clamp(-1.0, 1.0);
            stick.yaw = dx * 75.0;
            stick.pitch = -dy * 75.0;
        }
    }

    // Кнопка режима перемещения крутилок [VR POS]
    let bx = st.btn_x * w;
    let by = st.btn_y * h;
    let btn_col = if st.edit_mode { 0xDD4CAF50 } else { 0x88181A24 };
    game.native_fill(batch, [bx, by, 58.0, 18.0], btn_col);
    game.native_text(
        batch,
        if st.edit_mode { "SAVE VR" } else { "VR POS" },
        [bx + 6.0, by + 5.0],
        0xFFFFFF,
        true,
    );

    // Рисуем обе крутилки (L = левая рука, R = правая рука)
    draw_stick(game, batch, &st.left, w, h, "L-HAND", st.edit_mode);
    draw_stick(game, batch, &st.right, w, h, "R-HAND", st.edit_mode);
}

pub fn on_key(game: &mut Game<'_>, key: &str, pressed: bool) {
    if key != "key.mouse.left" {
        return;
    }
    let [mx, my] = game.native_cursor();
    let Some(r) = game.renderer.as_ref() else {
        return;
    };
    let batch = HudBatch::new([r.config.width, r.config.height]);
    let (w, h) = (batch.width.max(1.0), batch.height.max(1.0));

    let mut guard = VR.lock().unwrap();
    let st = guard.get_or_insert_with(VrState::default);

    if !pressed {
        if st.active_target.is_some() && st.edit_mode {
            save_layout(game, st);
        }
        st.active_target = None;
        return;
    }

    // Проверка нажатия на кнопку [VR POS / SAVE VR]
    let bx = st.btn_x * w;
    let by = st.btn_y * h;
    if (bx..=bx + 58.0).contains(&mx) && (by..=by + 18.0).contains(&my) {
        st.edit_mode = !st.edit_mode;
        if !st.edit_mode {
            save_layout(game, st);
        }
        return;
    }

    // Проверка попадания пальца в левую или правую крутилку
    let hit = |s: &Stick| (mx - s.x * w).hypot(my - s.y * h) <= s.radius * 1.35;
    if hit(&st.left) {
        st.active_target = Some(1);
    } else if hit(&st.right) {
        st.active_target = Some(2);
    }
}

pub fn apply_hand_pose(
    hand: Hand,
    x: &mut f32,
    y: &mut f32,
    z: &mut f32,
    pitch: &mut f32,
    yaw: &mut f32,
    roll: &mut f32,
) {
    let guard = VR.lock().unwrap();
    let Some(st) = guard.as_ref() else {
        return;
    };

    // Выдвигаем обе руки вперёд как в VR, чтобы их было хорошо видно и ими можно было крутить
    match hand {
        Hand::Off => {
            *x -= 0.12;
            *y -= 0.05;
            *z -= 0.18;
            *pitch += st.left.pitch;
            *yaw += st.left.yaw;
            *roll += st.left.yaw * 0.25;
        }
        Hand::Main => {
            *x += 0.12;
            *y -= 0.05;
            *z -= 0.18;
            *pitch += st.right.pitch;
            *yaw += st.right.yaw;
            *roll += st.right.yaw * 0.25;
        }
    }
}
