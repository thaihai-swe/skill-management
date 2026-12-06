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
