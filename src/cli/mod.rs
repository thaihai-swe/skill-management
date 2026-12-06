pub mod manage;
pub mod source;

use crate::config::DeploymentMode;
use crate::paths::AppPaths;
use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "asm",
    version,
    about = "Universal AI Agent Skill Manager — interactive TUI & CLI"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    Source(SourceArgs),
    Install(InstallArgs),
    Remove(RemoveArgs),
    Enable(ToggleArgs),
    Disable(ToggleArgs),
    Migrate(MigrateArgs),
    List(ListArgs),
    Search(SearchArgs),
    Info(InfoArgs),
    Doctor(DoctorArgs),
}

#[derive(Args, Debug)]
pub struct SourceArgs {
    #[command(subcommand)]
    pub action: SourceCommand,
}

#[derive(Subcommand, Debug)]
pub enum SourceCommand {
    Add {
        alias: String,
        uri_or_path: String,
        #[arg(long)]
        project: bool,
    },
    List,
    Sync {
        alias: Option<String>,
    },
    Remove {
        alias: String,
        #[arg(long)]
        project: bool,
    },
    Enable { alias: String },
    Disable { alias: String },
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliMode {
    Symlink,
    Copy,
}

impl From<CliMode> for DeploymentMode {
    fn from(value: CliMode) -> Self {
        match value {
            CliMode::Symlink => DeploymentMode::Symlink,
            CliMode::Copy => DeploymentMode::Copy,
        }
    }
}

#[derive(Args, Debug)]
pub struct InstallArgs {
    pub skill: String,
    #[arg(long)]
    pub global: bool,
    #[arg(long)]
    pub project: Option<PathBuf>,
    #[arg(long, value_enum)]
    pub mode: Option<CliMode>,
    #[arg(long = "agent")]
    pub agents: Vec<String>,
    #[arg(long)]
    pub backup_overwrite: bool,
    #[arg(long)]
    pub skip_existing: bool,
}

#[derive(Args, Debug)]
pub struct RemoveArgs {
    pub skill: String,
    #[arg(long)]
    pub global: bool,
    #[arg(long)]
    pub project: Option<PathBuf>,
    #[arg(long = "agent")]
    pub agents: Vec<String>,
}

#[derive(Args, Debug)]
pub struct ToggleArgs {
    pub skill: String,
    #[arg(long)]
    pub global: bool,
    #[arg(long)]
    pub project: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct MigrateArgs {
    pub skill: String,
    #[arg(long)]
    pub from: String,
    #[arg(long)]
    pub to: String,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(long)]
    pub global: bool,
    #[arg(long)]
    pub all: bool,
}

#[derive(Args, Debug)]
pub struct SearchArgs {
    pub query: String,
    #[arg(long)]
    pub source: Option<String>,
}

#[derive(Args, Debug)]
pub struct InfoArgs {
    pub skill: String,
}

#[derive(Args, Debug)]
pub struct DoctorArgs {
    #[arg(long)]
    pub heal: bool,
}

pub fn dispatch(cli: Cli, paths: &AppPaths) -> Result<()> {
    let Some(cmd) = cli.command else {
        return crate::tui::run_tui(paths.clone());
    };

    match cmd {
        Commands::Source(args) => source::handle(args, paths),
        Commands::Install(args) => manage::handle_install(args, paths),
        Commands::Remove(args) => manage::handle_remove(args, paths),
        Commands::Enable(args) => manage::handle_toggle(args, paths, true),
        Commands::Disable(args) => manage::handle_toggle(args, paths, false),
        Commands::Migrate(args) => manage::handle_migrate(args, paths),
        Commands::List(args) => manage::handle_list(args, paths),
        Commands::Search(args) => manage::handle_search(args, paths),
        Commands::Info(args) => manage::handle_info(args, paths),
        Commands::Doctor(args) => manage::handle_doctor(args, paths),
    }
}
