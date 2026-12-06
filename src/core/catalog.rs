use crate::core::scanner::scan_source_dir;
use crate::core::skill::Skill;
use crate::core::source::SourceRegistry;
use anyhow::{bail, Result};
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusFilter {
    #[default]
    All,
    Recommended,
    DeployedGlobal,
    DeployedProject,
    Unused,
    Disabled,
}

impl StatusFilter {
    pub fn label(&self) -> &'static str {
        match self {
            StatusFilter::All => "All",
            StatusFilter::Recommended => "Recommended",
            StatusFilter::DeployedGlobal => "Global",
            StatusFilter::DeployedProject => "Project",
            StatusFilter::Unused => "Unused",
            StatusFilter::Disabled => "Disabled",
        }
    }

    pub fn next(self) -> Self {
        match self {
            StatusFilter::All => StatusFilter::Recommended,
            StatusFilter::Recommended => StatusFilter::DeployedGlobal,
            StatusFilter::DeployedGlobal => StatusFilter::DeployedProject,
            StatusFilter::DeployedProject => StatusFilter::Unused,
            StatusFilter::Unused => StatusFilter::Disabled,
            StatusFilter::Disabled => StatusFilter::All,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub skills: Vec<Skill>,
}

impl Catalog {
    pub fn build(registry: &SourceRegistry) -> Result<Self> {
        let mut skills = Vec::new();
        for source in &registry.sources {
            if !source.enabled || !source.local_path.exists() {
                continue;
            }
            let found = scan_source_dir(&source.local_path, &source.alias, source.scope)?;
            skills.extend(found);
        }

        disambiguate(&mut skills);
        skills.sort_by(|a, b| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
                .then(a.source_alias.cmp(&b.source_alias))
        });

        Ok(Self { skills })
    }

    pub fn from_skills(mut skills: Vec<Skill>) -> Self {
        disambiguate(&mut skills);
        Self { skills }
    }

    pub fn resolve(&self, query: &str) -> Result<&Skill> {
        if let Some(exact_q) = self.skills.iter().find(|s| s.qualified_id == query) {
            return Ok(exact_q);
        }
        let by_name: Vec<&Skill> = self.skills.iter().filter(|s| s.name == query).collect();
        match by_name.len() {
            0 => bail!("Skill '{query}' not found in any active source"),
            1 => Ok(by_name[0]),
            _ => {
                let choices: Vec<&str> = by_name.iter().map(|s| s.qualified_id.as_str()).collect();
                bail!(
                    "Skill name '{query}' is ambiguous across sources ({}). Use <source>/<skill>.",
                    choices.join(", ")
                );
            }
        }
    }

    pub fn search<'a>(&'a self, source_filter: Option<&str>, query: &str) -> Vec<&'a Skill> {
        let trimmed = query.trim();
        let matcher = SkimMatcherV2::default();

        let candidates = self
            .skills
            .iter()
            .filter(|s| source_filter.is_none_or(|alias| s.source_alias == alias));

        if trimmed.is_empty() {
            return candidates.collect();
        }

        let mut scored: Vec<(i64, &Skill)> = candidates
            .filter_map(|skill| {
                let tags = skill.metadata.tags.join(" ");
                let haystacks = [
                    (skill.name.as_str(), 4i64),
                    (skill.qualified_id.as_str(), 3),
                    (skill.source_alias.as_str(), 2),
                    (tags.as_str(), 2),
                    (skill.metadata.description.as_str(), 1),
                ];
                let best = haystacks
                    .iter()
                    .filter_map(|(text, weight)| {
                        matcher.fuzzy_match(text, trimmed).map(|s| s * weight)
                    })
                    .max();
                best.map(|score| (score, skill))
            })
            .collect();

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.display_name.cmp(&b.1.display_name))
        });

        scored.into_iter().map(|(_, s)| s).collect()
    }
}

fn disambiguate(skills: &mut [Skill]) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for s in skills.iter() {
        *counts.entry(s.name.clone()).or_insert(0) += 1;
    }
    for s in skills.iter_mut() {
        if counts.get(&s.name).copied().unwrap_or(0) > 1 {
            s.display_name = s.qualified_id.clone();
        } else {
            s.display_name = s.name.clone();
        }
    }
}
