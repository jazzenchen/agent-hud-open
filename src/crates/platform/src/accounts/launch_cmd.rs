//! A command to copy into a terminal. Its profile applies to this CLI run.
use super::{homes, profile_login::Provider, AccountContext};
use agent_hud_agents::Os;
use serde_json::{json, Value};

pub(super) fn build(context: &AccountContext, params: &Value) -> Result<Value, String> {
    let provider = Provider::from_params(params)?;
    let home = match params.get("home").filter(|v| !v.is_null()) {
        Some(value) => homes::paths(&context.home, &json!([value]))?.pop(),
        None => crate::os::variable(&context.env, provider.home_env()),
    };
    let executable = crate::os::find_engine(&context.home, &context.env, provider.cli())
        .and_then(|path| path.into_os_string().into_string().ok())
        .unwrap_or_else(|| provider.cli().into());
    let windows = crate::os::OS == Os::Windows;
    let command = format_command(
        windows,
        provider,
        home.as_deref().and_then(|p| p.to_str()),
        &executable,
    )?;
    Ok(
        json!({"provider":provider.cli(), "shell":if windows {"powershell"} else {"sh"}, "command":command}),
    )
}

pub(super) fn format_command(
    windows: bool,
    provider: Provider,
    home: Option<&str>,
    executable: &str,
) -> Result<String, String> {
    if home
        .into_iter()
        .chain([executable])
        .any(|path| path.chars().any(char::is_control))
    {
        return Err("The account folder or executable contains a control character".into());
    }
    let var = provider.home_env();
    if windows {
        let cmd = format!("& {}", ps_literal(executable));
        let value = home.map_or_else(|| "$null".to_owned(), ps_literal);
        Ok(format!(
            "& {{ $previous = $env:{var}; try {{ $env:{var} = {value}; {cmd} }} finally {{ $env:{var} = $previous }} }}"
        ))
    } else {
        let literal = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
        let cmd = literal(executable);
        Ok(match home {
            None => format!("(unset {var} && exec {cmd})"),
            Some(home) => format!("{var}={} {cmd}", literal(home)),
        })
    }
}

fn ps_literal(text: &str) -> String {
    // Smart quotes are also delimiters in PowerShell. Insert those characters
    // by code point so that the parser preserves the exact filesystem name.
    let mut literal = String::from("'");
    let mut expression = false;
    for ch in text.chars() {
        match ch {
            '\'' => literal.push_str("''"),
            '‘' | '’' | '‚' | '‛' => {
                expression = true;
                literal.push_str(&format!("' + [char]{} + '", ch as u32));
            }
            _ => literal.push(ch),
        }
    }
    literal.push('\'');
    if expression {
        format!("({literal})")
    } else {
        literal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_commands_quote_paths_and_scope_the_environment() {
        assert_eq!(
            format_command(false, Provider::Codex, Some("/a'b c"), "codex").unwrap(),
            "CODEX_HOME='/a'\\''b c' 'codex'"
        );
        assert_eq!(format_command(true, Provider::Claude, Some("C:\\o'hara"), "claude").unwrap(),
                   "& { $previous = $env:CLAUDE_CONFIG_DIR; try { $env:CLAUDE_CONFIG_DIR = 'C:\\o''hara'; & 'claude' } finally { $env:CLAUDE_CONFIG_DIR = $previous } }");
        assert!(format_command(false, Provider::Claude, Some("/one\ntwo"), "claude").is_err());
    }
}
