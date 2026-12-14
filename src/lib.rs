//! Remember a conflicted merge, including edits outside the conflict hunks.

pub mod apply;
pub mod conflict;
pub mod delete;
pub mod fixup;
pub mod git;
pub mod memory;
pub mod record;
pub mod rename;
pub mod snapshot;
pub mod view;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "git-mememe")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Snapshot an unresolved merge under `name`.
    Snapshot {
        name: String,
        /// Replace an existing pending snapshot of this name.
        #[arg(long)]
        force: bool,
    },
    /// Record the finished merge for a snapshot.
    Record {
        name: String,
        /// Record the staged index as the merge commit, leaving HEAD and the index in place.
        #[arg(long)]
        staged: bool,
    },
    /// Delete the recorded resolution and pending snapshot for `name`.
    Delete { name: String },
    /// Rename a recorded resolution and pending snapshot.
    Rename { from: String, to: String },
    /// Replay a recorded resolution onto the current conflict.
    Apply { name: String },
    /// Show one resolution, or list them when no name is given.
    View { name: Option<String> },
    /// Rewrite stored mememes into the two-commit form. Temporary.
    Fixup,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Snapshot { name, force } => snapshot::snapshot(&name, force),
        Cmd::Record { name, staged } => record::record(&name, staged),
        Cmd::Delete { name } => delete::delete(&name),
        Cmd::Rename { from, to } => rename::rename(&from, &to),
        Cmd::Apply { name } => {
            if !apply::apply(&name)? {
                std::process::exit(1);
            }
            Ok(())
        }
        Cmd::View { name } => match name {
            Some(name) => {
                let text = view::show(&name)?;
                print!("{text}");
                Ok(())
            }
            None => {
                let text = view::list()?;
                if text.is_empty() {
                    println!("no mememes");
                    std::process::exit(1);
                }
                print!("{text}");
                Ok(())
            }
        },
        Cmd::Fixup => fixup::fixup(),
    }
}
