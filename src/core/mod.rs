pub mod catalog;
pub mod detector;
pub mod scanner;
pub mod skill;
pub mod source;

pub use catalog::{Catalog, StatusFilter};
pub use detector::{
    detect_agents, detect_project_tags, is_broken_link, scan_agent_directories, AgentPresence,
    DiscoveredDiskEntry,
};
pub use scanner::scan_source_dir;
pub use skill::{
    is_skill_dir, lint_skill, parse_skill_markdown, scaffold_skill, Skill, SkillLintReport,
    SkillMetadata,
};
pub use source::{SourceEntry, SourceKind, SourceRegistry, SourceScope, SyncReport};
