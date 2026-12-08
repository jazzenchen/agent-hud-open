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

/// Lays the glass named `key` (the panel, the dock, one of its ends) at
/// `shape` behind the window's page, in the look's light or dark, clear or
/// frosted, as much of it as the piece's transparency draws, or takes it
/// away (None). Answers whether the system has glass.
#[tauri::command]
pub async fn hud_glass(
    window: tauri::WebviewWindow,
    key: String,
    shape: Option<GlassShape>,
    dark: bool,
    clear: Option<bool>,
    transparency: Option<f64>,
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
    if let Some(shape) = shape {
        let finite = [shape.x, shape.y, shape.width, shape.height, shape.radius]
            .iter()
            .all(|value| value.is_finite());
        if !finite || shape.width < 1.0 || shape.height < 1.0 || shape.radius < 0.0 {
            return Err(
                "A HUD glass shape must be a finite rectangle at least one point wide and tall"
                    .into(),
            );
        }
    }
    let transparency = transparency.unwrap_or(0.);
    if !(0. ..=1.).contains(&transparency) {
        return Err("A HUD glass's transparency is between 0 and 1".into());
    }
    Ok(host::lay_glass(
        &window,
        key,
        shape,
        dark,
        clear.unwrap_or(false),
        transparency,
    ))
}
