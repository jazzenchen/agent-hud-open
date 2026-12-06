//! The glass lab on Windows: the system backdrop Tauri lays behind the
//! whole window (Acrylic, Mica, Tabbed, Blur), or none.
use super::LabOptions;

pub(super) fn apply(window: &tauri::WebviewWindow, options: LabOptions) -> Result<String, String> {
    use tauri::window::{Color, Effect, EffectState, EffectsBuilder};
    let effect = match options.kind.as_str() {
        "acrylic" => Some(Effect::Acrylic),
        "mica" => Some(if options.dark == Some(true) {
            Effect::MicaDark
        } else if options.dark == Some(false) {
            Effect::MicaLight
        } else {
            Effect::Mica
        }),
        "tabbed" => Some(if options.dark == Some(true) {
            Effect::TabbedDark
        } else if options.dark == Some(false) {
            Effect::TabbedLight
        } else {
            Effect::Tabbed
        }),
        "blur" => Some(Effect::Blur),
        _ => None,
    };
    let effects = effect.map(|effect| {
        let mut builder = EffectsBuilder::new()
            .effect(effect)
            .state(EffectState::Active);
        if let Some([r, g, b, a]) = options.tint {
            let byte = |value: f64| (value.clamp(0., 1.) * 255.).round() as u8;
            builder = builder.color(Color(byte(r), byte(g), byte(b), byte(a)));
        }
        if options.radius > 0. {
            builder = builder.radius(options.radius);
        }
        builder.build()
    });
    window.set_effects(effects).map_err(|e| e.to_string())?;
    Ok(format!("laid {:?}", options.kind))
}

/// Nothing to write down here: the effects are the whole window's.
pub(super) fn watch(_app: &tauri::AppHandle) {}

/// The comparison windows' glass steps are a Mac's question only.
pub(super) fn glass_hidden(_window: &tauri::WebviewWindow, _hidden: bool) -> Result<(), String> {
    Ok(())
}

pub(super) fn glass_size(_window: &tauri::WebviewWindow, _whole: bool) -> Result<(), String> {
    Ok(())
}

pub(super) fn reorder(_window: &tauri::WebviewWindow) -> Result<(), String> {
    Ok(())
}

/// The glass the comparison windows lay: Acrylic.
pub(super) const COMPARED_GLASS: &str = "acrylic";
