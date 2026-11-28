use std::sync::Mutex;

#[derive(Clone, Copy)]
pub struct Stick {
    pub x: f32, // позиция 0.0..1.0 на экране
    pub y: f32,
    pub radius: f32,
    pub yaw: f32,
    pub pitch: f32,
}

pub struct VrState {
    pub edit_mode: bool,
    pub btn_x: f32, // кнопка [VR POS] для перетаскивания крутилок
    pub btn_y: f32,
    pub left: Stick,
    pub right: Stick,
    pub active_target: Option<u8>, // 1 = левая крутилка, 2 = правая крутилка
    pub loaded: bool,
}

impl Default for VrState {
    fn default() -> Self {
        Self {
            edit_mode: false,
            btn_x: 0.46,
            btn_y: 0.04,
            left: Stick { x: 0.22, y: 0.72, radius: 44.0, yaw: 0.0, pitch: 0.0 },
            right: Stick { x: 0.78, y: 0.72, radius: 44.0, yaw: 0.0, pitch: 0.0 },
            active_target: None,
            loaded: false,
        }
    }
}

pub static VR: Mutex<Option<VrState>> = Mutex::new(None);
