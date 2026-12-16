//! How a Simple HUD draws usage round and beside each logo (use-hud-config.ts
//! `screenSettings`): concentric rings, a segmented ring, bars, the number
//! alone, or nothing, the logos alone. Settings saved before the choice
//! existed had only a rings switch.
use serde_json::{json, Value};

/// Every Simple style, as settings store it and agents name it.
pub const SIMPLE_STYLES: &[&str] = &["rings", "segments", "bars", "numbers", "logos"];

/// What each style draws, as get_hud's catalog lists it.
pub(crate) fn described() -> Value {
    json!({
        "rings": "one ring per window round the logo, the first outermost",
        "segments": "one ring round the logo, split into a segment per window, the first on top (the default)",
        "bars": "one bar per window beside the logo, the first on top",
        "numbers": "the most used window's percentage beside the logo",
        "logos": "the logos alone: no rings, bars or numbers, whatever showNumbers says"
    })
}

/// The style a screen draws from its settings, most specific first (its own,
/// then the screens' defaults): the first scope that names a style, or that was
/// saved with its rings off, which draws the number alone; else the default.
pub fn simple_style<'a>(scopes: impl IntoIterator<Item = &'a Value>) -> &'static str {
    for scope in scopes {
        if let Some(style) = scope["simpleStyle"]
            .as_str()
            .and_then(|s| SIMPLE_STYLES.iter().find(|known| **known == s))
        {
            return style;
        }
        if scope["showsRings"] == Value::Bool(false) {
            return "numbers";
        }
    }
    "segments"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_style_wins_and_rings_off_reads_as_numbers() {
        let own = json!({"simpleStyle": "bars"});
        let defaults = json!({"showsRings": false});
        assert_eq!(simple_style([&own, &defaults]), "bars");
        assert_eq!(simple_style([&json!({}), &defaults]), "numbers");
        assert_eq!(
            simple_style([
                &json!({"showsRings": false}),
                &json!({"simpleStyle": "rings"})
            ]),
            "numbers"
        );
        assert_eq!(
            simple_style([&json!({"showsRings": true}), &json!({})]),
            "segments"
        );
        assert_eq!(
            simple_style([&json!({"simpleStyle": "ring"}), &Value::Null]),
            "segments"
        );
        assert_eq!(
            simple_style([&json!({"simpleStyle": "logos"}), &defaults]),
            "logos"
        );
    }

    #[test]
    fn the_catalog_describes_every_style() {
        let described = described();
        let mut names: Vec<&str> = described
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut known = SIMPLE_STYLES.to_vec();
        names.sort_unstable();
        known.sort_unstable();
        assert_eq!(names, known);
    }
}
