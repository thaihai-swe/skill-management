pub mod engine;
pub mod formatter;
pub mod fs_ops;
pub mod manifest;

pub use engine::{
    adopt_unmanaged_skill, deploy_skills, find_broken_links, find_drifted_copies,
    find_unmanaged_disk_skills, heal_broken_links, migrate_skill, preflight_conflicts,
    remove_skill, summarize_skill_status, sync_drifted_copies, toggle_skill, BrokenLinkIssue,
    ConflictPolicy, CopyDrift, DeployReport, SkillStatusSummary, UnmanagedConflict,
};
pub use formatter::format_skill_content;
pub use fs_ops::{
    backup_existing, compute_fingerprint, copy_dir_recursive, deploy_to_target,
    is_symlink_pointing_to, path_occupied, remove_target_entry, LinkOutcome,
};
pub use manifest::{vault_entry_path, DeploymentRecord, DeploymentStore, ManifestFile};
