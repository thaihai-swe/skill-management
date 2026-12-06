use crate::config::{load_or_init, resolve_sources_cache_dir, Config, DeploymentMode, Scope};
use crate::core::{
    detect_agents, AgentPresence, Catalog, Skill, SourceRegistry, SourceScope, StatusFilter,
};
use crate::deploy::{
    deploy_skills, find_broken_links, heal_broken_links, migrate_skill, remove_skill,
    summarize_skill_status, toggle_skill, BrokenLinkIssue, ConflictPolicy, DeploymentStore,
    SkillStatusSummary,
};
use crate::paths::AppPaths;
use crate::tui::modals::state::{
    ActiveModal, AddSourceField, AddSourceModal, BrowserReturnTarget, ConfirmAction, ConfirmModal,
    ConflictModal, DeployModal, DeployScopeChoice, DirBrowserModal, MigrateDirection, MigrateModal,
    PendingDeploymentParams,
};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Sources,
    Skills,
    Preview,
}

impl FocusPane {
    pub fn next(self) -> Self {
        match self {
            FocusPane::Sources => FocusPane::Skills,
            FocusPane::Skills => FocusPane::Preview,
            FocusPane::Preview => FocusPane::Sources,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            FocusPane::Sources => FocusPane::Preview,
            FocusPane::Skills => FocusPane::Sources,
            FocusPane::Preview => FocusPane::Skills,
        }
    }
}

pub struct App {
    pub paths: AppPaths,
    pub config: Config,
    pub registry: SourceRegistry,
    pub catalog: Catalog,
    pub store: DeploymentStore,
    pub agents_presence: BTreeMap<String, AgentPresence>,
    pub broken_links: Vec<BrokenLinkIssue>,
    pub focus: FocusPane,
    pub selected_source_idx: usize,
    pub selected_skill_idx: usize,
    pub checked_skills: HashSet<String>,
    pub search_active: bool,
    pub search_query: String,
    pub status_filter: StatusFilter,
    pub preview_scroll: u16,
    pub status_message: Option<(String, bool)>,
    pub modal: ActiveModal,
    pub should_quit: bool,
}

impl App {
    pub fn bootstrap(paths: AppPaths) -> Result<Self> {
        let config = load_or_init(&paths)?;
        let registry = SourceRegistry::load(&paths)?;
        let catalog = Catalog::build(&registry)?;
        let store = DeploymentStore::load(&paths)?;
        let agents_presence = detect_agents(&config, &paths.project_root);
        let broken_links = find_broken_links(&config, &store, &catalog, &paths.project_root);

        let mut app = Self {
            paths,
            config,
            registry,
            catalog,
            store,
            agents_presence,
            broken_links,
            focus: FocusPane::Skills,
            selected_source_idx: 0,
            selected_skill_idx: 0,
            checked_skills: HashSet::new(),
            search_active: false,
            search_query: String::new(),
            status_filter: StatusFilter::All,
            preview_scroll: 0,
            status_message: None,
            modal: ActiveModal::None,
            should_quit: false,
        };

        if !app.broken_links.is_empty() {
            app.set_error(format!(
                "{} broken symlink(s) detected — press [h] to repair",
                app.broken_links.len()
            ));
        }

        Ok(app)
    }

    pub fn reload_all(&mut self) -> Result<()> {
        self.config = load_or_init(&self.paths)?;
        self.registry = SourceRegistry::load(&self.paths)?;
        self.catalog = Catalog::build(&self.registry)?;
        self.store = DeploymentStore::load(&self.paths)?;
        self.agents_presence = detect_agents(&self.config, &self.paths.project_root);
        self.broken_links =
            find_broken_links(&self.config, &self.store, &self.catalog, &self.paths.project_root);
        self.clamp_indices();
        Ok(())
    }

    pub fn set_info(&mut self, msg: impl Into<String>) {
        self.status_message = Some((msg.into(), false));
    }

    pub fn set_error(&mut self, msg: impl Into<String>) {
        self.status_message = Some((msg.into(), true));
    }

    pub fn selected_source_alias(&self) -> Option<&str> {
        if self.selected_source_idx == 0 {
            None
        } else {
            self.registry
                .sources
                .get(self.selected_source_idx - 1)
                .map(|s| s.alias.as_str())
        }
    }

    pub fn visible_skills(&self) -> Vec<(&Skill, SkillStatusSummary)> {
        let source_filter = self.selected_source_alias();
        let matched = self.catalog.search(source_filter, &self.search_query);

        matched
            .into_iter()
            .filter_map(|skill| {
                let summary = summarize_skill_status(skill, &self.store);
                let passes = match self.status_filter {
                    StatusFilter::All => true,
                    StatusFilter::DeployedGlobal => summary.is_deployed_global(),
                    StatusFilter::DeployedProject => summary.is_deployed_project(),
                    StatusFilter::Unused => summary.is_unused(),
                    StatusFilter::Disabled => summary.is_disabled_only(),
                };
                passes.then_some((skill, summary))
            })
            .collect()
    }

    pub fn highlighted_skill(&self) -> Option<&Skill> {
        let visible = self.visible_skills();
        visible.get(self.selected_skill_idx).map(|(s, _)| *s)
    }

    pub fn target_skill_ids(&self) -> Vec<String> {
        if !self.checked_skills.is_empty() {
            let visible = self.visible_skills();
            let mut ids: Vec<String> = visible
                .iter()
                .filter(|(s, _)| self.checked_skills.contains(&s.qualified_id))
                .map(|(s, _)| s.qualified_id.clone())
                .collect();
            if ids.is_empty() {
                ids = self.checked_skills.iter().cloned().collect();
            }
            ids
        } else if let Some(skill) = self.highlighted_skill() {
            vec![skill.qualified_id.clone()]
        } else {
            Vec::new()
        }
    }

    fn clamp_indices(&mut self) {
        let max_source = self.registry.sources.len();
        if self.selected_source_idx > max_source {
            self.selected_source_idx = max_source;
        }
        let skill_count = self.visible_skills().len();
        if skill_count == 0 {
            self.selected_skill_idx = 0;
        } else if self.selected_skill_idx >= skill_count {
            self.selected_skill_idx = skill_count - 1;
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        if !matches!(self.modal, ActiveModal::None) {
            self.handle_modal_key(key);
            return;
        }

        if self.search_active {
            self.handle_search_key(key);
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.modal = ActiveModal::Help,
            KeyCode::Tab => self.focus = self.focus.next(),
            KeyCode::BackTab => self.focus = self.focus.prev(),
            KeyCode::Char('/') => {
                self.search_active = true;
            }
            KeyCode::Esc => {
                if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.clamp_indices();
                    self.set_info("Cleared search filter");
                } else if !self.checked_skills.is_empty() {
                    self.checked_skills.clear();
                    self.set_info("Cleared selection");
                }
            }
            KeyCode::Char('f') => {
                self.status_filter = self.status_filter.next();
                self.selected_skill_idx = 0;
                self.preview_scroll = 0;
                self.set_info(format!("Filter: {}", self.status_filter.label()));
            }
            KeyCode::Char('+') | KeyCode::Char('n') | KeyCode::F(2) => {
                self.modal = ActiveModal::AddSource(AddSourceModal::new());
            }
            KeyCode::Char('s') => self.action_sync_sources(),
            KeyCode::Char('h') => self.action_open_heal_confirm(),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.preview_scroll = self.preview_scroll.saturating_sub(10);
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.preview_scroll = self.preview_scroll.saturating_add(10);
            }
            KeyCode::Char('a') => self.action_open_deploy_modal(),
            KeyCode::Char('d') => self.action_toggle_skills(),
            KeyCode::Char('m') => self.action_open_migrate_modal(),
            KeyCode::Char('r') | KeyCode::Delete => self.action_open_remove_confirm(),
            KeyCode::Char(' ') if self.focus == FocusPane::Skills => self.action_toggle_check(),
            KeyCode::Enter => self.action_enter(),
            KeyCode::Down | KeyCode::Char('j') => self.move_cursor(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_cursor(-1),
            KeyCode::PageDown => self.preview_scroll = self.preview_scroll.saturating_add(10),
            KeyCode::PageUp => self.preview_scroll = self.preview_scroll.saturating_sub(10),
            _ => {}
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.search_query.clear();
                self.search_active = false;
                self.selected_skill_idx = 0;
                self.preview_scroll = 0;
            }
            KeyCode::Enter => {
                self.search_active = false;
            }
            KeyCode::Backspace => {
                self.search_query.pop();
                self.selected_skill_idx = 0;
                self.preview_scroll = 0;
            }
            KeyCode::Char(c) => {
                self.search_query.push(c);
                self.selected_skill_idx = 0;
                self.preview_scroll = 0;
            }
            _ => {}
        }
    }

    fn move_cursor(&mut self, delta: isize) {
        match self.focus {
            FocusPane::Sources => {
                let len = self.registry.sources.len() + 1;
                let next = (self.selected_source_idx as isize + delta).clamp(0, (len - 1) as isize);
                self.selected_source_idx = next as usize;
                self.selected_skill_idx = 0;
                self.preview_scroll = 0;
            }
            FocusPane::Skills => {
                let len = self.visible_skills().len();
                if len > 0 {
                    let next = (self.selected_skill_idx as isize + delta).clamp(0, (len - 1) as isize);
                    self.selected_skill_idx = next as usize;
                    self.preview_scroll = 0;
                }
            }
            FocusPane::Preview => {
                if delta > 0 {
                    self.preview_scroll = self.preview_scroll.saturating_add(delta as u16);
                } else {
                    self.preview_scroll = self.preview_scroll.saturating_sub((-delta) as u16);
                }
            }
        }
    }

    fn action_toggle_check(&mut self) {
        let Some(skill) = self.highlighted_skill().map(|s| s.qualified_id.clone()) else {
            return;
        };
        if !self.checked_skills.remove(&skill) {
            self.checked_skills.insert(skill);
        }
        self.move_cursor(1);
    }

    fn action_enter(&mut self) {
        match self.focus {
            FocusPane::Sources => {
                if self.selected_source_idx > 0 {
                    if let Some(src) = self.registry.sources.get(self.selected_source_idx - 1) {
                        let alias = src.alias.clone();
                        let next_enabled = !src.enabled;
                        match self.registry.set_enabled(&self.paths, &alias, next_enabled) {
                            Ok(()) => {
                                let _ = self.reload_all();
                                let state = if next_enabled { "enabled" } else { "disabled" };
                                self.set_info(format!("Source '{alias}' {state}"));
                            }
                            Err(e) => self.set_error(e.to_string()),
                        }
                    }
                }
            }
            FocusPane::Skills | FocusPane::Preview => {
                if self.highlighted_skill().is_some() {
                    self.modal = ActiveModal::Details;
                }
            }
        }
    }

    fn action_sync_sources(&mut self) {
        let results = self.registry.sync_all(&self.paths);
        let mut updated = 0usize;
        let mut errors = Vec::new();
        for res in results {
            match res {
                Ok(r) if r.updated => updated += 1,
                Ok(_) => {}
                Err(e) => errors.push(e.to_string()),
            }
        }
        let _ = self.reload_all();
        if errors.is_empty() {
            self.set_info(format!("Synced sources ({updated} updated)"));
        } else {
            self.set_error(format!("Sync completed with errors: {}", errors.join("; ")));
        }
    }

    fn action_open_deploy_modal(&mut self) {
        let skill_ids = self.target_skill_ids();
        if skill_ids.is_empty() {
            self.set_error("No skill selected to deploy");
            return;
        }
        let agent_ids: Vec<String> = self
            .config
            .agents
            .iter()
            .filter(|(_, cfg)| cfg.enabled)
            .map(|(id, _)| id.clone())
            .collect();
        let selected_agents: BTreeSet<String> = agent_ids.iter().cloned().collect();

        self.modal = ActiveModal::Deploy(DeployModal {
            skill_ids,
            mode: self.config.settings.default_deployment_mode,
            scope_choice: DeployScopeChoice::CurrentProject,
            custom_project_dir: None,
            agent_ids,
            selected_agents,
            cursor: 0,
        });
    }

    fn action_toggle_skills(&mut self) {
        let ids = self.target_skill_ids();
        if ids.is_empty() {
            self.set_error("No skill selected to toggle");
            return;
        }

        if ids.len() > 1 && self.config.settings.confirm_destructive_actions {
            let any_enabled = ids.iter().any(|id| {
                self.catalog
                    .resolve(id)
                    .map(|s| summarize_skill_status(s, &self.store))
                    .is_ok_and(|sum| sum.global_enabled + sum.project_enabled > 0)
            });
            if any_enabled {
                self.modal = ActiveModal::Confirm(ConfirmModal {
                    title: "Confirm Bulk Disable".to_string(),
                    summary_lines: vec![
                        format!("Toggle {} selected skills?", ids.len()),
                        "Symlinks will be detached and Copies moved to the managed vault."
                            .to_string(),
                    ],
                    action: ConfirmAction::BulkDisable { skill_ids: ids },
                    selected_yes: true,
                });
                return;
            }
        }

        self.execute_toggle_skills(&ids);
    }

    fn execute_toggle_skills(&mut self, ids: &[String]) {
        let scope_filter = match self.status_filter {
            StatusFilter::DeployedGlobal => Some(Scope::Global),
            StatusFilter::DeployedProject => Some(Scope::Project(self.paths.project_root.clone())),
            _ => None,
        };

        let mut toggled = 0usize;
        let mut last_state = false;
        let mut errors = Vec::new();
        for id in ids {
            if let Ok(skill) = self.catalog.resolve(id) {
                let s_id = skill.qualified_id.clone();
                let s_name = skill.name.clone();
                match toggle_skill(
                    &self.paths,
                    &mut self.store,
                    &s_id,
                    &s_name,
                    scope_filter.as_ref(),
                    None,
                ) {
                    Ok((now_enabled, n)) => {
                        toggled += n;
                        last_state = now_enabled;
                    }
                    Err(e) => errors.push(e.to_string()),
                }
            }
        }

        let _ = self.reload_all();
        if toggled > 0 {
            let label = if last_state { "Enabled" } else { "Disabled" };
            self.set_info(format!("{label} {toggled} deployment(s)"));
        } else if !errors.is_empty() {
            self.set_error(errors.join("; "));
        }
    }

    fn action_open_migrate_modal(&mut self) {
        let Some(skill) = self.highlighted_skill() else {
            self.set_error("Highlight a skill to migrate");
            return;
        };
        let summary = summarize_skill_status(skill, &self.store);
        let default_dir = if summary.global_enabled > 0 {
            MigrateDirection::GlobalToCurrentProject
        } else {
            MigrateDirection::CurrentProjectToGlobal
        };
        self.modal = ActiveModal::Migrate(MigrateModal {
            skill_id: skill.qualified_id.clone(),
            skill_name: skill.name.clone(),
            direction: default_dir,
            custom_project_dir: None,
            cursor: 0,
        });
    }

    fn action_open_remove_confirm(&mut self) {
        if self.focus == FocusPane::Sources {
            if self.selected_source_idx == 0 {
                self.set_error("Cannot remove 'All Sources'");
                return;
            }
            if let Some(src) = self.registry.sources.get(self.selected_source_idx - 1) {
                self.modal = ActiveModal::Confirm(ConfirmModal {
                    title: "Remove Source Registry Entry".to_string(),
                    summary_lines: vec![
                        format!("Source: {} ({})", src.alias, src.scope.label()),
                        format!("URI: {}", src.uri),
                        "Local directories on disk are preserved; remote caches are cleaned."
                            .to_string(),
                    ],
                    action: ConfirmAction::RemoveSource {
                        alias: src.alias.clone(),
                        scope: src.scope,
                    },
                    selected_yes: false,
                });
            }
            return;
        }

        let skill_ids = self.target_skill_ids();
        if skill_ids.is_empty() {
            self.set_error("No skill selected to remove");
            return;
        }
        let scope_hint = match self.status_filter {
            StatusFilter::DeployedGlobal => Some(Scope::Global),
            StatusFilter::DeployedProject => Some(Scope::Project(self.paths.project_root.clone())),
            _ => None,
        };
        let scope_text = scope_hint
            .as_ref()
            .map(|s| s.label())
            .unwrap_or("All scopes (Global & Project)");

        self.modal = ActiveModal::Confirm(ConfirmModal {
            title: "Confirm Undeploy / Remove Skill".to_string(),
            summary_lines: vec![
                format!("Skills: {}", skill_ids.join(", ")),
                format!("Scope: {scope_text}"),
                "This unlinks/deletes deployed target files and removes manifest records."
                    .to_string(),
            ],
            action: ConfirmAction::RemoveSkills {
                skill_ids,
                scope_hint,
            },
            selected_yes: false,
        });
    }

    fn action_open_heal_confirm(&mut self) {
        if self.broken_links.is_empty() {
            self.set_info("No broken symlinks detected");
            return;
        }
        let mut lines = vec![format!(
            "Found {} broken symlink(s):",
            self.broken_links.len()
        )];
        for issue in self.broken_links.iter().take(5) {
            let act = if issue.can_repoint {
                "repoint"
            } else {
                "remove"
            };
            lines.push(format!("• {} [{}] -> {act}", issue.skill_name, issue.agent_id));
        }
        self.modal = ActiveModal::Confirm(ConfirmModal {
            title: "Heal Broken Symlinks".to_string(),
            summary_lines: lines,
            action: ConfirmAction::HealBrokenLinks,
            selected_yes: true,
        });
    }

    fn handle_modal_key(&mut self, key: KeyEvent) {
        let current = std::mem::replace(&mut self.modal, ActiveModal::None);
        match current {
            ActiveModal::None => {}
            ActiveModal::Help | ActiveModal::Details => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('?')) {
                    self.modal = ActiveModal::None;
                } else {
                    self.modal = current;
                }
            }
            ActiveModal::AddSource(mut m) => match key.code {
                KeyCode::Esc => self.modal = ActiveModal::None,
                KeyCode::Tab | KeyCode::Down => {
                    m.next_field();
                    self.modal = ActiveModal::AddSource(m);
                }
                KeyCode::BackTab | KeyCode::Up => {
                    m.prev_field();
                    self.modal = ActiveModal::AddSource(m);
                }
                KeyCode::Char(' ') if m.field == AddSourceField::Scope => {
                    m.scope = match m.scope {
                        SourceScope::Global => SourceScope::Project,
                        SourceScope::Project => SourceScope::Global,
                    };
                    self.modal = ActiveModal::AddSource(m);
                }
                KeyCode::Left | KeyCode::Right if m.field == AddSourceField::Scope => {
                    m.scope = match m.scope {
                        SourceScope::Global => SourceScope::Project,
                        SourceScope::Project => SourceScope::Global,
                    };
                    self.modal = ActiveModal::AddSource(m);
                }
                KeyCode::Enter => {
                    if m.field != AddSourceField::Submit && (m.alias.is_empty() || m.uri.is_empty()) {
                        m.next_field();
                        self.modal = ActiveModal::AddSource(m);
                    } else {
                        let cache_dir = resolve_sources_cache_dir(&self.paths, &self.config);
                        match self.registry.add_source(
                            &self.paths,
                            &cache_dir,
                            &m.alias,
                            &m.uri,
                            m.scope,
                        ) {
                            Ok(entry) => {
                                let _ = self.reload_all();
                                self.set_info(format!(
                                    "Added {} source '{}'",
                                    entry.scope.label(),
                                    entry.alias
                                ));
                            }
                            Err(e) => {
                                m.error = Some(e.to_string());
                                self.modal = ActiveModal::AddSource(m);
                            }
                        }
                    }
                }
                KeyCode::Backspace => {
                    match m.field {
                        AddSourceField::Alias => {
                            m.alias.pop();
                        }
                        AddSourceField::Uri => {
                            m.uri.pop();
                        }
                        _ => {}
                    }
                    self.modal = ActiveModal::AddSource(m);
                }
                KeyCode::Char(c) => {
                    match m.field {
                        AddSourceField::Alias => m.alias.push(c),
                        AddSourceField::Uri => m.uri.push(c),
                        _ => {}
                    }
                    self.modal = ActiveModal::AddSource(m);
                }
                _ => self.modal = ActiveModal::AddSource(m),
            },
            ActiveModal::Deploy(mut m) => match key.code {
                KeyCode::Esc => self.modal = ActiveModal::None,
                KeyCode::Up | KeyCode::Char('k') => {
                    m.cursor = m.cursor.saturating_sub(1);
                    self.modal = ActiveModal::Deploy(m);
                }
                KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                    if m.cursor + 1 < m.total_rows() {
                        m.cursor += 1;
                    } else {
                        m.cursor = 0;
                    }
                    self.modal = ActiveModal::Deploy(m);
                }
                KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') => {
                    match m.cursor {
                        0 => {
                            m.mode = match m.mode {
                                DeploymentMode::Symlink => DeploymentMode::Copy,
                                DeploymentMode::Copy => DeploymentMode::Symlink,
                            };
                            self.modal = ActiveModal::Deploy(m);
                        }
                        1 => {
                            m.scope_choice = match m.scope_choice {
                                DeployScopeChoice::Global => DeployScopeChoice::CurrentProject,
                                DeployScopeChoice::CurrentProject => {
                                    DeployScopeChoice::SelectedProject
                                }
                                DeployScopeChoice::SelectedProject => DeployScopeChoice::Global,
                            };
                            self.modal = ActiveModal::Deploy(m);
                        }
                        idx if idx >= 2 && idx < 2 + m.agent_ids.len() => {
                            let agent = m.agent_ids[idx - 2].clone();
                            if !m.selected_agents.remove(&agent) {
                                m.selected_agents.insert(agent);
                            }
                            self.modal = ActiveModal::Deploy(m);
                        }
                        _ => self.modal = ActiveModal::Deploy(m),
                    }
                }
                KeyCode::Enter => {
                    if m.cursor == 1 && m.scope_choice == DeployScopeChoice::SelectedProject {
                        let start = m
                            .custom_project_dir
                            .clone()
                            .unwrap_or_else(|| self.paths.project_root.clone());
                        self.modal = ActiveModal::DirBrowser(DirBrowserModal::new(
                            start,
                            BrowserReturnTarget::Deploy(m),
                        ));
                    } else if m.cursor == m.confirm_row() || m.cursor >= 2 {
                        let scope = m.resolved_scope(&self.paths.project_root);
                        let agents: Vec<String> = m.selected_agents.iter().cloned().collect();
                        self.execute_deploy(
                            PendingDeploymentParams {
                                skill_ids: m.skill_ids,
                                mode: m.mode,
                                scope,
                                agent_ids: agents,
                            },
                            ConflictPolicy::Ask,
                        );
                    } else {
                        m.cursor += 1;
                        self.modal = ActiveModal::Deploy(m);
                    }
                }
                _ => self.modal = ActiveModal::Deploy(m),
            },
            ActiveModal::Migrate(mut m) => match key.code {
                KeyCode::Esc => self.modal = ActiveModal::None,
                KeyCode::Up | KeyCode::Down | KeyCode::Tab => {
                    m.cursor = if m.cursor == 0 { 1 } else { 0 };
                    self.modal = ActiveModal::Migrate(m);
                }
                KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if m.cursor == 0 => {
                    m.direction = m.direction.next();
                    self.modal = ActiveModal::Migrate(m);
                }
                KeyCode::Enter => {
                    if m.cursor == 0
                        && m.direction == MigrateDirection::CurrentProjectToSelectedProject
                    {
                        let start = m
                            .custom_project_dir
                            .clone()
                            .unwrap_or_else(|| self.paths.project_root.clone());
                        self.modal = ActiveModal::DirBrowser(DirBrowserModal::new(
                            start,
                            BrowserReturnTarget::Migrate(m),
                        ));
                    } else {
                        let (from_scope, to_scope) = match m.direction {
                            MigrateDirection::GlobalToCurrentProject => (
                                Scope::Global,
                                Scope::Project(self.paths.project_root.clone()),
                            ),
                            MigrateDirection::CurrentProjectToGlobal => (
                                Scope::Project(self.paths.project_root.clone()),
                                Scope::Global,
                            ),
                            MigrateDirection::CurrentProjectToSelectedProject => (
                                Scope::Project(self.paths.project_root.clone()),
                                Scope::Project(
                                    m.custom_project_dir
                                        .clone()
                                        .unwrap_or_else(|| self.paths.project_root.clone()),
                                ),
                            ),
                        };
                        match migrate_skill(
                            &self.paths,
                            &self.config,
                            &mut self.store,
                            &self.catalog,
                            &m.skill_id,
                            &m.skill_name,
                            &from_scope,
                            &to_scope,
                            ConflictPolicy::BackupAndOverwrite,
                        ) {
                            Ok(rep) => {
                                let _ = self.reload_all();
                                self.set_info(format!(
                                    "Migrated '{}' ({} target(s))",
                                    m.skill_name,
                                    rep.deployed.len()
                                ));
                            }
                            Err(e) => self.set_error(e.to_string()),
                        }
                    }
                }
                _ => self.modal = ActiveModal::Migrate(m),
            },
            ActiveModal::DirBrowser(mut b) => match key.code {
                KeyCode::Esc => match *b.return_to {
                    BrowserReturnTarget::Deploy(d) => self.modal = ActiveModal::Deploy(d),
                    BrowserReturnTarget::Migrate(m) => self.modal = ActiveModal::Migrate(m),
                },
                KeyCode::Up | KeyCode::Char('k') => {
                    b.selected = b.selected.saturating_sub(1);
                    self.modal = ActiveModal::DirBrowser(b);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if !b.entries.is_empty() && b.selected + 1 < b.entries.len() {
                        b.selected += 1;
                    }
                    self.modal = ActiveModal::DirBrowser(b);
                }
                KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => {
                    b.go_up();
                    self.modal = ActiveModal::DirBrowser(b);
                }
                KeyCode::Enter | KeyCode::Right => {
                    b.enter_selected();
                    self.modal = ActiveModal::DirBrowser(b);
                }
                KeyCode::Char(' ') | KeyCode::Char('s') => {
                    let chosen = b.current_dir.clone();
                    match *b.return_to {
                        BrowserReturnTarget::Deploy(mut d) => {
                            d.custom_project_dir = Some(chosen);
                            d.scope_choice = DeployScopeChoice::SelectedProject;
                            d.cursor = d.confirm_row();
                            self.modal = ActiveModal::Deploy(d);
                        }
                        BrowserReturnTarget::Migrate(mut m) => {
                            m.custom_project_dir = Some(chosen);
                            m.cursor = 1;
                            self.modal = ActiveModal::Migrate(m);
                        }
                    }
                }
                _ => self.modal = ActiveModal::DirBrowser(b),
            },
            ActiveModal::Confirm(mut c) => match key.code {
                KeyCode::Esc | KeyCode::Char('n') => self.modal = ActiveModal::None,
                KeyCode::Left | KeyCode::Right | KeyCode::Tab => {
                    c.selected_yes = !c.selected_yes;
                    self.modal = ActiveModal::Confirm(c);
                }
                KeyCode::Char('y') => self.execute_confirm_action(c.action),
                KeyCode::Enter => {
                    if c.selected_yes {
                        self.execute_confirm_action(c.action);
                    }
                }
                _ => self.modal = ActiveModal::Confirm(c),
            },
            ActiveModal::Conflict(mut c) => match key.code {
                KeyCode::Esc => {
                    self.set_info("Deployment aborted");
                    self.modal = ActiveModal::None;
                }
                KeyCode::Left | KeyCode::Up => {
                    c.selected_option = c.selected_option.saturating_sub(1);
                    self.modal = ActiveModal::Conflict(c);
                }
                KeyCode::Right | KeyCode::Down | KeyCode::Tab => {
                    c.selected_option = (c.selected_option + 1) % 3;
                    self.modal = ActiveModal::Conflict(c);
                }
                KeyCode::Enter => match c.selected_option {
                    0 => self.execute_deploy(c.pending, ConflictPolicy::BackupAndOverwrite),
                    1 => self.execute_deploy(c.pending, ConflictPolicy::Skip),
                    _ => self.set_info("Deployment aborted"),
                },
                _ => self.modal = ActiveModal::Conflict(c),
            },
        }
    }

    fn execute_deploy(&mut self, pending: PendingDeploymentParams, policy: ConflictPolicy) {
        let mut resolved_skills = Vec::new();
        for id in &pending.skill_ids {
            if let Ok(skill) = self.catalog.resolve(id) {
                resolved_skills.push(skill);
            }
        }

        if resolved_skills.is_empty() {
            self.set_error("Selected skills could not be resolved");
            return;
        }

        let mut target_store = match &pending.scope {
            Scope::Project(root) if *root != self.store.project_root => {
                match DeploymentStore::load_with_project(&self.paths, root) {
                    Ok(s) => s,
                    Err(e) => {
                        self.set_error(e.to_string());
                        return;
                    }
                }
            }
            _ => self.store.clone(),
        };

        match deploy_skills(
            &self.paths,
            &self.config,
            &mut target_store,
            &resolved_skills,
            pending.mode,
            &pending.scope,
            &pending.agent_ids,
            policy,
        ) {
            Ok(report) => {
                if !report.conflicts.is_empty() && policy == ConflictPolicy::Ask {
                    self.modal = ActiveModal::Conflict(ConflictModal {
                        conflicts: report.conflicts,
                        pending,
                        selected_option: 0,
                    });
                    return;
                }
                self.checked_skills.clear();
                let _ = self.reload_all();
                self.set_info(format!(
                    "Deployed {} target(s) ({} skipped, {} backed up)",
                    report.deployed.len(),
                    report.skipped.len(),
                    report.backups.len()
                ));
            }
            Err(e) => self.set_error(e.to_string()),
        }
    }

    fn execute_confirm_action(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::RemoveSkills {
                skill_ids,
                scope_hint,
            } => {
                let mut total = 0usize;
                for id in &skill_ids {
                    if let Ok(skill) = self.catalog.resolve(id) {
                        let s_id = skill.qualified_id.clone();
                        let s_name = skill.name.clone();
                        if let Ok(n) = remove_skill(
                            &self.paths,
                            &mut self.store,
                            &s_id,
                            &s_name,
                            scope_hint.as_ref(),
                            None,
                        ) {
                            total += n;
                        }
                    }
                }
                self.checked_skills.clear();
                let _ = self.reload_all();
                self.set_info(format!("Removed {total} deployment(s)"));
            }
            ConfirmAction::RemoveSource { alias, scope } => {
                let cache_dir = resolve_sources_cache_dir(&self.paths, &self.config);
                match self
                    .registry
                    .remove_source(&self.paths, &cache_dir, &alias, Some(scope))
                {
                    Ok(_) => {
                        let _ = self.reload_all();
                        self.set_info(format!("Removed source '{alias}'"));
                    }
                    Err(e) => self.set_error(e.to_string()),
                }
            }
            ConfirmAction::BulkDisable { skill_ids } => {
                self.execute_toggle_skills(&skill_ids);
            }
            ConfirmAction::HealBrokenLinks => {
                match heal_broken_links(&self.paths, &self.config, &mut self.store, &self.catalog)
                {
                    Ok((repointed, cleaned)) => {
                        let _ = self.reload_all();
                        self.set_info(format!(
                            "Healed broken links: {repointed} repointed, {cleaned} cleaned"
                        ));
                    }
                    Err(e) => self.set_error(e.to_string()),
                }
            }
        }
    }
}
