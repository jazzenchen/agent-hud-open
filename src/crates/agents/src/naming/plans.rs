//! The plan beside an account's name (Open's `SourceStatus.planLabel`):
//! Claude's and Codex's tiers and Cursor's new Ultra in their own names, any
//! other code as words.
//! Provider codes stay out of the UI.

/// The badge for `plan` of `provider` (the app's provider id), or none for an
/// empty plan.
pub fn plan_label(provider: &str, plan: &str) -> Option<String> {
    if plan.is_empty() {
        return None;
    }
    let tier = match (provider, plan.to_lowercase().as_str()) {
        // Anthropic's names since October 2026: Max 5x is Max, Max 20x Ultra.
        // OpenAI's Pro 100 allows ten times Plus since November 2026.
        ("claude", "max_5x") => Some("Max"),
        ("claude", "max_20x") => Some("Ultra"),
        ("codex", "prolite") => Some("Pro x10"),
        ("codex", "pro") => Some("Pro x20"),
        // A ChatGPT Business Premium seat, as Codex's own client names it.
        ("codex", "self_serve_business_prolite") => Some("Business Premium"),
        // The X Subscription's Ultra; the legacy plan is plain `ultra`.
        ("cursor", "unified_ultra") => Some("Ultra"),
        _ => None,
    };
    if let Some(tier) = tier {
        return Some(tier.into());
    }
    // Better than Open, which capitalised every code as Swift does: an
    // underscore is a space ("pro_plus" was "Pro_Plus"), and a name already
    // written in both cases keeps its casing ("SuperGrok" was "Supergrok").
    let spaced = plan.replace('_', " ");
    let mixed = spaced.chars().any(char::is_uppercase) && spaced.chars().any(char::is_lowercase);
    Some(if mixed { spaced } else { capitalized(&spaced) })
}

/// Swift's `capitalized`: each word's first letter upper case and the rest
/// lower, words split at spaces and hyphens.
fn capitalized(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    for c in text.chars() {
        if start {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        start = !c.is_alphanumeric();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::plan_label;

    #[test]
    fn newer_tiers_read_as_their_vendors_name_them() {
        assert_eq!(
            plan_label("codex", "self_serve_business_prolite").as_deref(),
            Some("Business Premium")
        );
        assert_eq!(
            plan_label("cursor", "unified_ultra").as_deref(),
            Some("Ultra")
        );
        assert_eq!(plan_label("cursor", "premium").as_deref(), Some("Premium"));
        assert_eq!(plan_label("copilot", "max").as_deref(), Some("Max"));
    }
}
