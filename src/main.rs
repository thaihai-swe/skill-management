use anyhow::Result;
use asm::cli::{dispatch, Cli};
use asm::logger;
use asm::paths::AppPaths;
use clap::Parser;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = AppPaths::discover()?;
    logger::init(&paths.cache_dir, cli.verbose);
    dispatch(cli, &paths)
}
