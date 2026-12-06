use anyhow::Result;
use asm::cli::{dispatch, Cli};
use asm::paths::AppPaths;
use clap::Parser;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = AppPaths::discover()?;
    dispatch(cli, &paths)
}
