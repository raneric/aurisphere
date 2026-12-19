//! `aurisphere`: headphone virtual surround for PipeWire desktops.

mod cli;
mod commands;

use clap::Parser;

fn main() -> anyhow::Result<()> {
    let arguments = cli::Arguments::parse();
    commands::run(arguments.command)
}
