use crate::core::skill::{is_skill_dir, Skill};
use crate::core::source::SourceScope;
use anyhow::Result;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const DEFAULT_EXCLUDED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    ".venv",
    "venv",
    "vendor",
    ".asm",
];

#[derive(Debug, Default, Clone)]
pub struct IgnoreRules {
    patterns: Vec<String>,
}

impl IgnoreRules {
    pub fn from_dir(root: &Path) -> Self {
        let ignore_file = root.join(".skillignore");
        let Ok(content) = fs::read_to_string(ignore_file) else {
            return Self::default();
        };
        let patterns = content
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.trim_end_matches('/').to_string())
            .collect();
        Self { patterns }
    }

    pub fn is_ignored(&self, root: &Path, path: &Path) -> bool {
        let rel = path.strip_prefix(root).unwrap_or(path);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();

        for pat in &self.patterns {
            let pat_clean = pat.trim_start_matches("./").trim_start_matches('/');
            if pat_clean.is_empty() {
                continue;
            }
            if wildcard_match(pat_clean, file_name) || wildcard_match(pat_clean, &rel_str) {
                return true;
            }
            if rel_str.starts_with(&format!("{pat_clean}/")) {
                return true;
            }
        }
        false
    }
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_p, mut star_t) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_p = Some(pi);
            star_t = ti;
            pi += 1;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}

pub fn scan_source_dir(
    root: &Path,
    source_alias: &str,
    source_scope: SourceScope,
) -> Result<Vec<Skill>> {
    if !root.exists() {
        return Ok(Vec::new());
    }

    let ignore_rules = IgnoreRules::from_dir(root);
    let mut skills = Vec::new();
    let mut seen_dirs: HashSet<PathBuf> = HashSet::new();

    let walker = WalkDir::new(root).follow_links(true).into_iter().filter_entry(|entry| {
        let path = entry.path();
        if path == root {
            return true;
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if entry.file_type().is_dir() && DEFAULT_EXCLUDED_DIRS.contains(&name) {
                return false;
            }
        }
        !ignore_rules.is_ignored(root, path)
    });

    for entry in walker.flatten() {
        let path = entry.path();
        if entry.file_type().is_dir() && is_skill_dir(path) {
            let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            if seen_dirs.insert(canonical) {
                if let Ok(skill) = Skill::from_dir(path.to_path_buf(), source_alias, source_scope) {
                    skills.push(skill);
                }
            }
        }
    }

    skills.sort_by(|a, b| a.name.cmp(&b.name).then(a.dir_path.cmp(&b.dir_path)));
    Ok(skills)
}
