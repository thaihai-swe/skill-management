use crate::core::parse_skill_markdown;
use std::path::Path;

/// Transform `SKILL.md` content for specific agent target formats (e.g. Cursor `.mdc`).
/// Only applied in Copy mode so Symlink mode keeps a live 1:1 link to the upstream file.
pub fn format_skill_content(raw: &str, target_path: &Path) -> String {
    let is_mdc = target_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mdc"));

    if !is_mdc {
        return raw.to_string();
    }

    let folder_name = target_path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("rule");
    let (meta, body) = parse_skill_markdown(raw, folder_name);

    // If raw already has `alwaysApply:` or `globs:`, preserve it as-is.
    if raw.contains("alwaysApply:") || raw.contains("globs:") {
        return raw.to_string();
    }

    let desc = meta.description.replace('"', "\\\"");
    format!(
        "---\ndescription: \"{desc}\"\nalwaysApply: false\n---\n{body}"
    )
}
