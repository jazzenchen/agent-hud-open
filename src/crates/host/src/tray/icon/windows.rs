//! The tray icon on Windows: the Agent HUD app emblem sized for a square
//! notification-area slot, with a crisp status badge when any agent is at
//! warning or critical usage.
use super::super::projection::{Level, Presentation};
use std::sync::OnceLock;

static BASE_ICON: OnceLock<(u32, u32, Vec<u8>)> = OnceLock::new();

fn decode_base() -> &'static (u32, u32, Vec<u8>) {
    BASE_ICON.get_or_init(|| {
        let bytes = include_bytes!("../windows-icon.png");
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
        let mut reader = decoder
            .read_info()
            .expect("embedded Windows tray icon must decode");
        let mut buffer = vec![0; reader.output_buffer_size().unwrap_or(64 * 64 * 4)];
        let info = reader
            .next_frame(&mut buffer)
            .expect("embedded Windows tray icon frame must decode");
        buffer.truncate(info.buffer_size());
        (info.width, info.height, buffer)
    })
}

fn alert_color(state: &Presentation) -> Option<[u8; 3]> {
    if state
        .levels
        .iter()
        .any(|level| matches!(level, Level::Critical))
    {
        Some(if state.light {
            [0xff, 0x3b, 0x30]
        } else {
            [0xff, 0x45, 0x3a]
        })
    } else if state
        .levels
        .iter()
        .any(|level| matches!(level, Level::Warning))
    {
        Some(if state.light {
            [0xff, 0xcc, 0x00]
        } else {
            [0xff, 0xd2, 0x3f]
        })
    } else {
        None
    }
}

fn overlay_badge(pixels: &mut [u8], width: u32, height: u32, color: [u8; 3], light: bool) {
    let cx = f64::from(width) * 0.78;
    let cy = f64::from(height) * 0.78;
    let inner = f64::from(width) * 0.145;
    let outer = inner + f64::from(width) * 0.045;
    let rim: [f64; 3] = if light {
        [248.0, 248.0, 248.0]
    } else {
        [18.0, 18.0, 20.0]
    };
    let fill = [
        f64::from(color[0]),
        f64::from(color[1]),
        f64::from(color[2]),
    ];
    for y in 0..height {
        for x in 0..width {
            let d = (f64::from(x) + 0.5 - cx).hypot(f64::from(y) + 0.5 - cy);
            if d > outer + 1.0 {
                continue;
            }
            let outer_alpha = (outer + 0.5 - d).clamp(0.0, 1.0);
            let inner_alpha = (inner + 0.5 - d).clamp(0.0, 1.0);
            let src: [f64; 3] = std::array::from_fn(|c| rim[c] + (fill[c] - rim[c]) * inner_alpha);
            let idx = ((y * width + x) * 4) as usize;
            let dst_a = f64::from(pixels[idx + 3]) / 255.0;
            let out_a = outer_alpha + dst_a * (1.0 - outer_alpha);
            if out_a <= 0.0 {
                continue;
            }
            for c in 0..3 {
                let dst = f64::from(pixels[idx + c]);
                let blended = (src[c] * outer_alpha + dst * dst_a * (1.0 - outer_alpha)) / out_a;
                pixels[idx + c] = blended.round().clamp(0.0, 255.0) as u8;
            }
            pixels[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

pub(crate) fn status_icon(state: &Presentation) -> tauri::image::Image<'static> {
    let (width, height, base) = decode_base();
    let mut pixels = base.clone();
    if let Some(color) = alert_color(state) {
        overlay_badge(&mut pixels, *width, *height, color, state.light);
    }
    tauri::image::Image::new_owned(pixels, *width, *height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_tray_uses_square_app_icon_with_optional_status_badge() {
        let idle = Presentation::default();
        let base = status_icon(&idle);
        assert_eq!((base.width(), base.height()), (64, 64));
        assert!(base.rgba().iter().skip(3).step_by(4).any(|&a| a > 200));

        let critical = Presentation {
            levels: vec![Level::Critical],
            ..Default::default()
        };
        let badged = status_icon(&critical);
        assert_eq!((badged.width(), badged.height()), (64, 64));
        assert_ne!(base.rgba(), badged.rgba());
    }
}
