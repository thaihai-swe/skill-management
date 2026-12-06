use crate::config::{DeploymentMode, Scope};
use crate::core::SourceScope;
use crate::deploy::UnmanagedConflict;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum ActiveModal {
    None,
    Help,
    Details,
    SkillMenu(SkillMenuModal),
    AddSource(AddSourceModal),
    Deploy(DeployModal),
    Migrate(MigrateModal),
    DirBrowser(DirBrowserModal),
    Confirm(ConfirmModal),
    Conflict(ConflictModal),
    NewProfile(NewProfileModal),
}

#[derive(Debug, Clone)]
pub struct SkillMenuModal {
    pub skill_ids: Vec<String>,
    pub title: String,
    pub cursor: usize, // 0=Deploy, 1=Enable/Disable, 2=Migrate, 3=Details, 4=Remove
}

impl SkillMenuModal {
    pub const ITEMS: [&'static str; 5] = [
        "Deploy / Install to Agents",
        "Toggle Enable / Disable",
        "Migrate Scope (Global <-> Project)",
        "Inspect Details & File Paths",
        "Remove / Undeploy",
    ];
}

#[derive(Debug, Clone)]
pub struct NewProfileModal {
    pub name: String,
    pub skill_ids: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddSourceField {
    Alias,
    Uri,
    Scope,
    Submit,
}

#[derive(Debug, Clone)]
pub struct AddSourceModal {
    pub alias: String,
    pub uri: String,
    pub scope: SourceScope,
    pub field: AddSourceField,
    pub error: Option<String>,
}

impl Default for AddSourceModal {
    fn default() -> Self {
        Self::new()
    }
}

impl AddSourceModal {
    pub fn new() -> Self {
        Self {
            alias: String::new(),
            uri: String::new(),
            scope: SourceScope::Global,
            field: AddSourceField::Uri,
            error: None,
        }
    }

    pub fn next_field(&mut self) {
        self.field = match self.field {
            AddSourceField::Uri => AddSourceField::Alias,
            AddSourceField::Alias => AddSourceField::Scope,
            AddSourceField::Scope => AddSourceField::Submit,
            AddSourceField::Submit => AddSourceField::Uri,
        };
    }

    pub fn prev_field(&mut self) {
        self.field = match self.field {
            AddSourceField::Uri => AddSourceField::Submit,
            AddSourceField::Alias => AddSourceField::Uri,
            AddSourceField::Scope => AddSourceField::Alias,
            AddSourceField::Submit => AddSourceField::Scope,
        };
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeployScopeChoice {
    Global,
    CurrentProject,
    SelectedProject,
}

#[derive(Debug, Clone)]
pub struct DeployModal {
    pub skill_ids: Vec<String>,
    pub mode: DeploymentMode,
    pub scope_choice: DeployScopeChoice,
    pub custom_project_dir: Option<PathBuf>,
    pub agent_ids: Vec<String>,
    pub selected_agents: BTreeSet<String>,
    pub cursor: usize,
}

impl DeployModal {
    pub fn total_rows(&self) -> usize {
        2 + self.agent_ids.len() + 1
    }

    pub fn confirm_row(&self) -> usize {
        2 + self.agent_ids.len()
    }

    pub fn resolved_scope(&self, current_project: &Path) -> Scope {
        match self.scope_choice {
            DeployScopeChoice::Global => Scope::Global,
            DeployScopeChoice::CurrentProject => Scope::Project(current_project.to_path_buf()),
            DeployScopeChoice::SelectedProject => Scope::Project(
                self.custom_project_dir
                    .clone()
                    .unwrap_or_else(|| current_project.to_path_buf()),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrateDirection {
    GlobalToCurrentProject,
    CurrentProjectToGlobal,
    CurrentProjectToSelectedProject,
}

impl MigrateDirection {
    pub fn label(&self) -> &'static str {
        match self {
            MigrateDirection::GlobalToCurrentProject => "Global -> Current Project",
            MigrateDirection::CurrentProjectToGlobal => "Current Project -> Global",
            MigrateDirection::CurrentProjectToSelectedProject => {
                "Current Project -> Selected Project"
            }
        }
    }

    pub fn next(self) -> Self {
        match self {
            MigrateDirection::GlobalToCurrentProject => MigrateDirection::CurrentProjectToGlobal,
            MigrateDirection::CurrentProjectToGlobal => {
                MigrateDirection::CurrentProjectToSelectedProject
            }
            MigrateDirection::CurrentProjectToSelectedProject => {
                MigrateDirection::GlobalToCurrentProject
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct MigrateModal {
    pub skill_id: String,
    pub skill_name: String,
    pub direction: MigrateDirection,
    pub custom_project_dir: Option<PathBuf>,
    pub cursor: usize,
}

#[derive(Debug, Clone)]
pub enum BrowserReturnTarget {
    Deploy(DeployModal),
    Migrate(MigrateModal),
}

#[derive(Debug, Clone)]
pub struct DirBrowserModal {
    pub current_dir: PathBuf,
    pub entries: Vec<PathBuf>,
    pub selected: usize,
    pub return_to: Box<BrowserReturnTarget>,
}

impl DirBrowserModal {
    pub fn new(start_dir: PathBuf, return_to: BrowserReturnTarget) -> Self {
        let mut modal = Self {
            current_dir: start_dir,
            entries: Vec::new(),
            selected: 0,
            return_to: Box::new(return_to),
        };
        modal.reload();
        modal
    }

    pub fn reload(&mut self) {
        let mut dirs_list = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.current_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if !name.starts_with('.') {
                            dirs_list.push(p);
                        }
                    }
                }
            }
        }
        dirs_list.sort();
        self.entries = dirs_list;
        self.selected = 0;
    }

    pub fn go_up(&mut self) {
        if let Some(parent) = self.current_dir.parent() {
            self.current_dir = parent.to_path_buf();
            self.reload();
        }
    }

    pub fn enter_selected(&mut self) {
        if let Some(sub) = self.entries.get(self.selected).cloned() {
            self.current_dir = sub;
            self.reload();
        }
    }
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    RemoveSkills {
        skill_ids: Vec<String>,
        scope_hint: Option<Scope>,
    },
    RemoveSource {
        alias: String,
        scope: SourceScope,
    },
    BulkDisable {
        skill_ids: Vec<String>,
    },
    HealBrokenLinks,
}

#[derive(Debug, Clone)]
pub struct ConfirmModal {
    pub title: String,
    pub summary_lines: Vec<String>,
    pub action: ConfirmAction,
    pub selected_yes: bool,
}

#[derive(Debug, Clone)]
pub struct PendingDeploymentParams {
    pub skill_ids: Vec<String>,
    pub mode: DeploymentMode,
    pub scope: Scope,
    pub agent_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ConflictModal {
    pub conflicts: Vec<UnmanagedConflict>,
    pub pending: PendingDeploymentParams,
    pub selected_option: usize,
}
