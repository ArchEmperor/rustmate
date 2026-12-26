use rustmate::performance::Mode;
use windows::Win32::UI::WindowsAndMessaging::{CreateIcon, HICON};
use windows::core::Result;

const SIZE: i32 = 32;
const TEETH: f32 = 8.0;
const BODY_RADIUS: f32 = 12.0;
const TOOTH_HEIGHT: f32 = 3.5;
const HOLE_RADIUS: f32 = 7.5;

/// Color shows the mode, a hollow gear means the dGPU is off.
pub fn create(mode: Option<Mode>, dgpu_on: bool) -> Result<HICON> {
    let [r, g, b] = match mode {
        None => [150, 150, 150],
        Some(Mode::Silent) => [80, 160, 255],
        Some(Mode::Balance) => [60, 210, 130],
        Some(Mode::Performance) => [255, 110, 60],
    };
    let center = (SIZE - 1) as f32 / 2.0;
    let mut bgra = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x as f32 - center, y as f32 - center);
            let distance = dx.hypot(dy);
            let tooth = ((dy.atan2(dx) * TEETH).cos() * 2.0 + 0.5).clamp(0.0, 1.0);
            let mut alpha = (BODY_RADIUS + TOOTH_HEIGHT * tooth - distance + 0.5).clamp(0.0, 1.0);
            if !dgpu_on {
                alpha *= (distance - HOLE_RADIUS + 0.5).clamp(0.0, 1.0);
            }
            bgra.extend([b, g, r, (alpha * 255.0) as u8]);
        }
    }
    let mask = [0u8; (SIZE * SIZE / 8) as usize];
    unsafe { CreateIcon(None, SIZE, SIZE, 1, 32, mask.as_ptr(), bgra.as_ptr()) }
}
