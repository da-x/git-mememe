//! Remember a conflicted merge, including edits outside the conflict hunks.

pub mod apply;
pub mod clear;
pub mod conflict;
pub mod copy;
pub mod delete;
pub mod diff;
pub mod exists;
pub mod git;
pub mod list;
pub mod memory;
pub mod record;
pub mod rename;
pub mod show;
pub mod snapshot;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::io::IsTerminal;

#[derive(Parser)]
#[command(name = "git-mememe")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

// Leave display order unset. Clap otherwise numbers subcommands as they are
// declared, and that number is sorted ahead of the name.
#[derive(Subcommand)]
#[command(next_display_order = None)]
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
    Delete {
        name: String,
        /// Delete every mememe under this name, including the name itself.
        #[arg(long)]
        prefix: bool,
    },
    /// Exit 0 when a recorded fix for `name` is stored.
    Exists { name: String },
    /// Print the second-order diff of two recorded resolutions.
    Diff {
        /// Recorded resolution to compare from.
        from: String,
        /// Recorded resolution to compare to.
        to: String,
    },
    /// Clear stored mememes.
    Clear {
        #[command(subcommand)]
        cmd: ClearCmd,
    },
    /// Rename a recorded resolution and pending snapshot.
    Rename { from: String, to: String },
    /// Copy a recorded resolution and pending snapshot.
    Copy {
        from: String,
        to: String,
        /// Copy every mememe under `from`, rewriting that prefix to `to`.
        #[arg(long)]
        prefix: bool,
        /// Overwrite an existing destination.
        #[arg(long)]
        force: bool,
    },
    /// Replay a recorded resolution onto the current conflict.
    ///
    /// Pathspecs after `--` are optional. When omitted, every changed path is replayed.
    Apply {
        name: String,
        /// Apply even when no merge is in progress.
        #[arg(long)]
        force: bool,
        /// Optional pathspecs. When omitted, every changed path is replayed.
        #[arg(last = true)]
        paths: Vec<String>,
    },
    /// List every resolution, or one when a name is given.
    List { name: Option<String> },
    /// Print the diff from the unresolved snapshot to the fix.
    ///
    /// Other arguments are passed to `git diff`.
    Show {
        /// The mememe name and any arguments passed through to `git diff`.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

// Same unset display order as `Cmd`, so `clear` subcommands sort by name.
#[derive(Subcommand)]
#[command(next_display_order = None)]
enum ClearCmd {
    /// Delete every pending snapshot, leaving recorded resolutions in place.
    Pending,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Snapshot { name, force } => snapshot::snapshot(&name, force),
        Cmd::Record { name, staged } => record::record(&name, staged),
        Cmd::Delete { name, prefix } => delete::delete(&name, prefix),
        Cmd::Exists { name } => {
            if !exists::exists(&name)? {
                std::process::exit(1);
            }
            Ok(())
        }
        Cmd::Diff { from, to } => diff::diff(&from, &to),
        Cmd::Clear { cmd } => match cmd {
            ClearCmd::Pending => clear::pending(),
        },
        Cmd::Rename { from, to } => rename::rename(&from, &to),
        Cmd::Copy { from, to, prefix, force } => copy::copy(&from, &to, prefix, force),
        Cmd::Apply { name, force, paths } => {
            if !apply::apply(&name, force, &paths)? {
                std::process::exit(1);
            }
            Ok(())
        }
        Cmd::List { name } => {
            let color = std::io::stdout().is_terminal();
            match name {
                Some(name) => {
                    let text = list::show(&name, color)?;
                    print!("{text}");
                    Ok(())
                }
                None => {
                    let text = list::list(color)?;
                    if text.is_empty() {
                        println!("no mememes");
                        std::process::exit(1);
                    }
                    print!("{text}");
                    Ok(())
                }
            }
        }
        Cmd::Show { args } => show::show(&args),
    }
}
