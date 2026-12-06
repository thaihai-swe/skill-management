use crate::cli::{SourceArgs, SourceCommand};
use crate::config::{load_or_init, resolve_sources_cache_dir};
use crate::core::{SourceRegistry, SourceScope};
use crate::paths::{shorten_home, AppPaths};
use anyhow::Result;

pub fn handle(args: SourceArgs, paths: &AppPaths) -> Result<()> {
    let config = load_or_init(paths)?;
    let cache_dir = resolve_sources_cache_dir(paths, &config);
    let mut registry = SourceRegistry::load(paths)?;

    match args.action {
        SourceCommand::Add {
            alias,
            uri_or_path,
            project,
        } => {
            let scope = if project {
                SourceScope::Project
            } else {
                SourceScope::Global
            };
            let entry = registry.add_source(paths, &cache_dir, &alias, &uri_or_path, scope)?;
            println!(
                "Added {} source '{}' ({}) -> {}",
                entry.scope.label(),
                entry.alias,
                entry.kind.label(),
                shorten_home(&entry.local_path)
            );
        }
        SourceCommand::List => {
            if registry.sources.is_empty() {
                println!("No skill sources registered. Use `asm source add <alias> <path|url>`.");
                return Ok(());
            }
            println!(
                "{:<20} {:<9} {:<11} {:<9} LOCATION",
                "ALIAS", "SCOPE", "KIND", "STATE"
            );
            for s in &registry.sources {
                let state = if s.enabled { "enabled" } else { "disabled" };
                println!(
                    "{:<20} {:<9} {:<11} {:<9} {}",
                    s.alias,
                    s.scope.label(),
                    s.kind.label(),
                    state,
                    s.uri
                );
            }
        }
        SourceCommand::Sync { alias } => {
            if let Some(a) = alias {
                let report = registry.sync_source(paths, &a)?;
                println!("{}: {}", report.alias, report.message);
            } else {
                let results = registry.sync_all(paths);
                if results.is_empty() {
                    println!("No enabled sources to sync.");
                }
                for res in results {
                    match res {
                        Ok(r) => println!("{}: {}", r.alias, r.message),
                        Err(e) => eprintln!("Sync error: {e}"),
                    }
                }
            }
        }
        SourceCommand::Remove { alias, project } => {
            let scope = if project {
                Some(SourceScope::Project)
            } else {
                None
            };
            let removed = registry.remove_source(paths, &cache_dir, &alias, scope)?;
            println!(
                "Removed {} source '{}'",
                removed.scope.label(),
                removed.alias
            );
        }
        SourceCommand::Enable { alias } => {
            registry.set_enabled(paths, &alias, true)?;
            println!("Enabled source '{alias}'");
        }
        SourceCommand::Disable { alias } => {
            registry.set_enabled(paths, &alias, false)?;
            println!("Disabled source '{alias}'");
        }
    }

    Ok(())
}
