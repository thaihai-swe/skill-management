pub mod engine;
pub mod fs_ops;
pub mod manifest;

pub use engine::{
    deploy_skills, find_broken_links, heal_broken_links, migrate_skill, preflight_conflicts,
    remove_skill, summarize_skill_status, toggle_skill, BrokenLinkIssue, ConflictPolicy,
    DeployReport, SkillStatusSummary, UnmanagedConflict,
};
pub use fs_ops::{
    backup_existing, copy_dir_recursive, deploy_to_target, is_symlink_pointing_to, path_occupied,
    remove_target_entry, LinkOutcome,
};
pub use manifest::{vault_entry_path, DeploymentRecord, DeploymentStore, ManifestFile};
