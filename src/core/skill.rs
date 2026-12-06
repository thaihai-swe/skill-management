use crate::core::source::SourceScope;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SkillMetadata {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RawFrontmatter {
    name: Option<String>,
    description: Option<String>,
    version: Option<String>,
    #[serde(default)]
    tags: Option<Vec<String>>,
    author: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub qualified_id: String,
    pub display_name: String,
    pub source_alias: String,
    pub source_scope: SourceScope,
    pub metadata: SkillMetadata,
    pub dir_path: PathBuf,
    pub skill_md_path: PathBuf,
    pub raw_content: String,
    pub body_content: String,
}

impl Skill {
    pub fn from_dir(
        dir_path: PathBuf,
        source_alias: &str,
        source_scope: SourceScope,
    ) -> Result<Self> {
        let skill_md_path = dir_path.join("SKILL.md");
        let raw_content = fs::read_to_string(&skill_md_path)
            .with_context(|| format!("Failed to read {}", skill_md_path.display()))?;

        let folder_name = dir_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unnamed-skill")
            .to_string();

        let (metadata, body_content) = parse_skill_markdown(&raw_content, &folder_name);
        let name = metadata.name.clone();
        let qualified_id = format!("{source_alias}/{name}");

        Ok(Self {
            name: name.clone(),
            qualified_id,
            display_name: name,
            source_alias: source_alias.to_string(),
            source_scope,
            metadata,
            dir_path,
            skill_md_path,
            raw_content,
            body_content,
        })
    }
}

pub fn parse_skill_markdown(raw: &str, folder_name: &str) -> (SkillMetadata, String) {
    let normalized = raw.replace("\r\n", "\n");
    let (frontmatter, body) = split_frontmatter(&normalized);

    let parsed_fm: Option<RawFrontmatter> =
        frontmatter.and_then(|yaml| serde_yaml::from_str::<RawFrontmatter>(yaml).ok());

    let fallback_desc = extract_fallback_description(&body);

    let metadata = match parsed_fm {
        Some(fm) => SkillMetadata {
            name: fm
                .name
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| folder_name.to_string()),
            description: fm
                .description
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback_desc),
            version: fm
                .version
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            tags: fm
                .tags
                .unwrap_or_default()
                .into_iter()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect(),
            author: fm
                .author
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        },
        None => SkillMetadata {
            name: folder_name.to_string(),
            description: fallback_desc,
            version: None,
            tags: Vec::new(),
            author: None,
        },
    };

    (metadata, body)
}

fn split_frontmatter(content: &str) -> (Option<&str>, String) {
    let trimmed_start = content.trim_start_matches('\u{feff}');
    if !trimmed_start.starts_with("---\n") && trimmed_start != "---" {
        return (None, content.to_string());
    }

    let after_open = &trimmed_start[4..];
    let mut offset = 0usize;
    for line in after_open.split_inclusive('\n') {
        let line_no_nl = line.trim_end_matches('\n').trim();
        if line_no_nl == "---" || line_no_nl == "..." {
            let yaml = &after_open[..offset];
            let body = after_open[offset + line.len()..].trim_start_matches('\n');
            return (Some(yaml), body.to_string());
        }
        offset += line.len();
    }

    if after_open.trim() == "---" || after_open.ends_with("\n---") {
        if let Some(pos) = after_open.rfind("\n---") {
            let yaml = &after_open[..pos];
            return (Some(yaml), String::new());
        }
    }

    (None, content.to_string())
}

fn extract_fallback_description(body: &str) -> String {
    let mut header: Option<String> = None;
    let mut paragraph_lines: Vec<String> = Vec::new();
    let mut in_paragraph = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if in_paragraph {
                break;
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            if header.is_none() && !in_paragraph {
                let h = rest.trim();
                if !h.is_empty() {
                    header = Some(h.to_string());
                }
                continue;
            } else if in_paragraph {
                break;
            }
        }
        if trimmed.starts_with('#') || trimmed.starts_with("```") {
            if in_paragraph {
                break;
            }
            continue;
        }
        in_paragraph = true;
        paragraph_lines.push(trimmed.to_string());
    }

    let paragraph = paragraph_lines.join(" ");
    match (header, paragraph.is_empty()) {
        (Some(h), false) => format!("{h}: {paragraph}"),
        (Some(h), true) => h,
        (None, false) => paragraph,
        (None, true) => String::new(),
    }
}

pub fn is_skill_dir(path: &Path) -> bool {
    path.is_dir() && path.join("SKILL.md").is_file()
}

/// Validation report for a `SKILL.md` package.
#[derive(Debug, Clone)]
pub struct SkillLintReport {
    pub name: String,
    pub has_frontmatter: bool,
    pub approx_tokens: usize,
    pub warnings: Vec<String>,
}

/// Create a new skill directory with a template `SKILL.md`.
pub fn scaffold_skill(parent_dir: &Path, name: &str) -> Result<PathBuf> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
        anyhow::bail!("Invalid skill name '{name}'");
    }
    let skill_dir = parent_dir.join(trimmed);
    let skill_md = skill_dir.join("SKILL.md");
    if skill_md.exists() {
        anyhow::bail!("Skill already exists at {}", skill_md.display());
    }
    fs::create_dir_all(&skill_dir)
        .with_context(|| format!("Failed to create directory {}", skill_dir.display()))?;
    let template = format!(
        "---\nname: \"{trimmed}\"\ndescription: \"Describe what {trimmed} helps the agent accomplish\"\nversion: \"0.1.0\"\ntags: [\"workflow\"]\nauthor: \"\"\n---\n# {trimmed}\n\nExplain when and how the AI coding agent should apply this skill.\n\n## Guidelines\n- Be concise and actionable.\n"
    );
    fs::write(&skill_md, template)
        .with_context(|| format!("Failed to write {}", skill_md.display()))?;
    Ok(skill_dir)
}

/// Lint a skill directory for frontmatter completeness and prompt size.
pub fn lint_skill(dir_path: &Path) -> Result<SkillLintReport> {
    let skill_md = dir_path.join("SKILL.md");
    let raw = fs::read_to_string(&skill_md)
        .with_context(|| format!("Failed to read {}", skill_md.display()))?;
    let normalized = raw.replace("\r\n", "\n");
    let (fm, _body) = split_frontmatter(&normalized);
    let has_frontmatter = fm.is_some();

    let folder_name = dir_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unnamed");
    let (meta, body) = parse_skill_markdown(&raw, folder_name);

    let word_count = raw.split_whitespace().count();
    let approx_tokens = ((word_count as f64) * 1.3).ceil() as usize;

    let mut warnings = Vec::new();
    if !has_frontmatter {
        warnings.push("Missing YAML frontmatter block (`---`).".to_string());
    }
    if meta.description.trim().is_empty() {
        warnings.push("Description is empty.".to_string());
    }
    if meta.tags.is_empty() {
        warnings.push("No `tags` defined (recommended for stack matching & search).".to_string());
    }
    if body.trim().is_empty() {
        warnings.push("Markdown body is empty.".to_string());
    }
    if approx_tokens > 4000 {
        warnings.push(format!(
            "Large skill (~{approx_tokens} tokens); consider splitting to save context."
        ));
    }

    Ok(SkillLintReport {
        name: meta.name,
        has_frontmatter,
        approx_tokens,
        warnings,
    })
}
