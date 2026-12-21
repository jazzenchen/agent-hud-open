pub(super) fn installed(executable: &str, id: &str) -> String {
    format!(r#""{executable}" hook {id}"#)
}
pub(super) fn terminal(executable: &str, id: &str) -> String {
    format!("& '{}' hook {id}", executable.replace('\'', "''"))
}
