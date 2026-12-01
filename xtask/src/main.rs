// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Build helpers. `cargo run -p xtask -- dist <dir>` writes the manpages
//! (`<dir>/man/man1/`) and the bash, zsh and fish completions
//! (`<dir>/completions/`) for `nalufx`, generated from its clap
//! definitions so they cannot drift from the real options.

use clap::CommandFactory;
use clap_complete::Shell;
use nalufx_cli::cli::Cli;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [task, dir] if task == "dist" => match dist(Path::new(dir)) {
            Ok(files) => {
                println!("wrote {files} files under {dir}");
                ExitCode::SUCCESS
            },
            Err(e) => {
                eprintln!("xtask dist: {e}");
                ExitCode::FAILURE
            },
        },
        _ => {
            eprintln!("usage: cargo run -p xtask -- dist <dir>");
            ExitCode::from(2)
        },
    }
}

/// Writes every manpage and completion under `dir`; returns how many.
///
/// # Errors
///
/// Any I/O error creating a directory or writing a file.
fn dist(dir: &Path) -> std::io::Result<usize> {
    let man = dir.join("man").join("man1");
    let completions = dir.join("completions");
    std::fs::create_dir_all(&man)?;
    std::fs::create_dir_all(&completions)?;
    let command = Cli::command();
    clap_mangen::generate_to(command.clone(), &man)?;
    let mut written = std::fs::read_dir(&man)?.count();
    for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
        let _ = clap_complete::generate_to(shell, &mut command.clone(), "nalufx", &completions)?;
        written += 1;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dist_writes_a_manpage_per_command_and_three_completions() {
        let dir = tempfile::tempdir().unwrap();
        let written = dist(dir.path()).unwrap();
        let man = dir.path().join("man/man1");
        let page = std::fs::read_to_string(man.join("nalufx.1")).unwrap();
        assert!(page.starts_with(".ie"), "not roff: {}", &page[..40.min(page.len())]);
        assert!(page.contains("allocate"), "the subcommands are listed");
        for sub in ["nalufx-allocate.1", "nalufx-forecast.1", "nalufx-report.1"] {
            assert!(man.join(sub).is_file(), "{sub} missing");
        }
        for file in ["nalufx.bash", "_nalufx", "nalufx.fish"] {
            let text = std::fs::read_to_string(dir.path().join("completions").join(file)).unwrap();
            assert!(text.contains("max-weight"), "{file} lacks an option");
        }
        assert_eq!(written, std::fs::read_dir(&man).unwrap().count() + 3);
    }
}
