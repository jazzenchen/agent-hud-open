//! Liquid Glass behind the HUD's open panel, where the system has it. The
//! page lays it once the panel is still and takes it away before the panel
//! moves, resizes or closes, so the glass never has to follow a tween.
use serde::Deserialize;

use super::{host, owner_for_window, HudWindows};

/// A rectangle in the HUD page's points and its corners' radius.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlassShape {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
}

/// How a glass moves with the piece's tween instead of waiting for it: grown
/// from `from` (in the page's points) to its shape, or, hidden, faded out,
/// over `seconds` on the cubic Bézier `ease`, the page's own tween.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlassMotion {
    pub from: Option<GlassShape>,
    pub seconds: f64,
    pub ease: [f64; 4],
}

fn finite_shape(shape: &GlassShape) -> bool {
    [shape.x, shape.y, shape.width, shape.height, shape.radius]
        .iter()
        .all(|value| value.is_finite())
        && shape.width >= 1.0
        && shape.height >= 1.0
        && shape.radius >= 0.0
}

/// Lays the glass named `key` (the panel, the dock, one of its ends) at
/// `shape` behind the window's page, in the look's light or dark, clear or
/// frosted, shown or (`visible: false`) laid hidden, or takes it away
/// (None). With `motion` it grows with the piece's tween or fades out with
/// it. Answers whether the system has glass.
#[tauri::command]
pub async fn hud_glass(
    window: tauri::WebviewWindow,
    key: String,
    shape: Option<GlassShape>,
    dark: bool,
    clear: Option<bool>,
    visible: Option<bool>,
    motion: Option<GlassMotion>,
    windows: tauri::State<'_, HudWindows>,
) -> Result<bool, String> {
    owner_for_window(&windows.0, &window)?;
    if key.is_empty()
        || key.len() > 32
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("A HUD glass is named with up to 32 letters, digits and dashes".into());
    }
    if shape.is_some_and(|shape| !finite_shape(&shape)) {
        return Err(
            "A HUD glass shape must be a finite rectangle at least one point wide and tall".into(),
        );
    }
    if let Some(motion) = motion {
        let ease = motion.ease;
        let curve = ease.iter().all(|value| value.is_finite())
            && (0.0..=1.0).contains(&ease[0])
            && (0.0..=1.0).contains(&ease[2]);
        if !motion.seconds.is_finite()
            || !(0.0..=2.0).contains(&motion.seconds)
            || !curve
            || motion.from.is_some_and(|from| !finite_shape(&from))
        {
            return Err("A HUD glass moves for up to two seconds on a cubic Bézier, from a finite rectangle".into());
        }
    }
    Ok(host::lay_glass(
        &window,
        key,
        shape,
        dark,
        clear.unwrap_or(false),
        visible.unwrap_or(true),
        motion,
    ))
}
