// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The AI command-line tool `nalufx report` writes with: Claude Code,
//! Codex or Antigravity, with its user's own sign-in and default model.
//!
//! With none chosen, `nalufx report` takes the one installed, or asks
//! once which of several and remembers the answer in the user's
//! `nalufx.toml` as `ai.tool`. `nalufx ai` shows them; `nalufx ai use`
//! changes the choice.

use crate::commands::table;
use crate::error::CliError;
use nalufx_api::config_file::ConfigFile;
use nalufx_llms::adapters::cli::AiTool;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

/// The setting that holds the choice, as an environment variable.
pub(crate) const TOOL_VAR: &str = "NALUFX_AI_TOOL";

/// What to tell someone with no tool installed.
const INSTALL: &str = "install Claude Code (`claude`), Codex (`codex`) or Antigravity (`agy`) \
                       and sign in to it once; or use an API provider with --provider";

/// The user's own `nalufx.toml`: `$XDG_CONFIG_HOME/nalufx`, else
/// `~/.config/nalufx`; `%APPDATA%\nalufx` on Windows.
#[must_use]
pub fn user_config() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("nalufx").join("nalufx.toml"))
}

/// The configuration file to read: the one given, else the user's own if
/// it exists.
#[must_use]
pub fn config_path(given: Option<&Path>) -> Option<PathBuf> {
    given.map(Path::to_path_buf).or_else(|| user_config().filter(|p| p.is_file()))
}

/// The tool for a report when no provider is named: the chosen one, the
/// only one installed, or, of several, the one the user picks now (or
/// the first, without a terminal to ask at).
///
/// # Errors
///
/// [`CliError::Input`] if no tool is installed, or the chosen one is not.
pub(crate) fn choose(file: &ConfigFile, save_to: Option<&Path>) -> Result<AiTool, CliError> {
    match current(file) {
        Some(name) => chosen(&name),
        None => first_use(save_to),
    }
}

/// The chosen tool's name: `NALUFX_AI_TOOL`, else the file's `ai.tool`.
pub(crate) fn current(file: &ConfigFile) -> Option<String> {
    std::env::var(TOOL_VAR)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| file.get(TOOL_VAR).map(String::from))
}

/// With no tool chosen: the only one installed, the one picked now, or
/// the first without a terminal to ask at.
fn first_use(save_to: Option<&Path>) -> Result<AiTool, CliError> {
    let installed: Vec<AiTool> = AiTool::installed().into_iter().map(|(t, _)| t).collect();
    let tool = match installed.as_slice() {
        [] => return Err(CliError::input("no AI tool is installed", INSTALL)),
        [only] => *only,
        several if can_ask() => {
            let tool = ask(several, &mut std::io::stdin().lock(), &mut std::io::stderr())?;
            note(&save(tool, save_to)?);
            tool
        },
        [first, ..] => {
            note(&format!("using {}; `nalufx ai use <tool>` chooses another", first.label()));
            *first
        },
    };
    Ok(tool)
}

/// The chosen tool, if it is still installed.
fn chosen(name: &str) -> Result<AiTool, CliError> {
    let tool = AiTool::from_name(name).ok_or_else(|| {
        CliError::input(
            format!("ai.tool `{name}` is not an AI tool"),
            "run `nalufx ai` to see them",
        )
    })?;
    match tool.find() {
        Some(_) => Ok(tool),
        None => Err(CliError::input(
            format!("{} (`{name}`), the chosen AI tool, is not installed", tool.label()),
            "install it, or run `nalufx ai` to choose another",
        )),
    }
}

/// Whether there is a person at a terminal to answer.
fn can_ask() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// Asks which of `tools` to use; Enter takes the first.
///
/// # Errors
///
/// [`CliError::Input`] if the answer cannot be read.
pub(crate) fn ask(
    tools: &[AiTool],
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<AiTool, CliError> {
    let unreadable = |e: std::io::Error| CliError::input(format!("no answer: {e}"), INSTALL);
    let _ = writeln!(out, "Which AI tool should nalufx write reports with?");
    for (i, t) in tools.iter().enumerate() {
        let _ = writeln!(out, "  {}. {} ({})", i + 1, t.label(), t.name());
    }
    loop {
        let _ = write!(out, "Choose 1-{} [1]: ", tools.len());
        let _ = out.flush();
        let mut line = String::new();
        if input.read_line(&mut line).map_err(unreadable)? == 0 {
            return Ok(tools[0]);
        }
        if let Some(i) = pick(&line, tools.len()) {
            return Ok(tools[i]);
        }
    }
}

/// The index an answer picks: blank for the first, else 1 to `n`.
fn pick(answer: &str, n: usize) -> Option<usize> {
    let a = answer.trim();
    if a.is_empty() {
        return Some(0);
    }
    a.parse::<usize>().ok().filter(|i| (1..=n).contains(i)).map(|i| i - 1)
}

/// A line for the person at the terminal, apart from the command's output.
pub(crate) fn note(text: &str) {
    eprintln!("nalufx: {text}");
}

/// `nalufx ai`: each tool, whether it is installed, and the choice.
///
/// # Errors
///
/// [`CliError::Input`] if the configuration file is not valid.
pub(crate) fn show(config: Option<&Path>) -> Result<String, CliError> {
    let file = crate::settings::file(config)?;
    let current = current(&file);
    let mut t = table(&["Tool", "Command", "Installed", "Chosen"]);
    for tool in AiTool::ALL {
        let installed = if tool.find().is_some() { "yes" } else { "no" };
        let mark = if current.as_deref() == Some(tool.name()) { "yes" } else { "" };
        let _ = t.add_row(vec![tool.label(), tool.name(), installed, mark]);
    }
    let how = match &current {
        Some(_) => "Change it with `nalufx ai use <command>`.".to_string(),
        None => "None chosen: `nalufx report` takes the only one installed, or asks once.\n\
                 Choose one now with `nalufx ai use <command>`."
            .to_string(),
    };
    Ok(format!(
        "{t}\nnalufx report writes with the chosen tool, signed in as you, with its own default \
         model.\n{how}"
    ))
}

/// `nalufx ai use <tool>`: remembers the choice.
///
/// # Errors
///
/// [`CliError::Input`] for a name that is not a tool, a tool that is not
/// installed, or a file that cannot be written.
pub(crate) fn use_tool(name: &str, config: Option<&Path>) -> Result<String, CliError> {
    let tool = chosen(name)?;
    let saved = save(tool, config)?;
    Ok(saved)
}

/// Saves `tool` as `ai.tool` in `path`, or in the user's own file.
fn save(tool: AiTool, path: Option<&Path>) -> Result<String, CliError> {
    let path = path.map(Path::to_path_buf).or_else(user_config).ok_or_else(|| {
        CliError::input("no home directory to save the choice in", "pass --config PATH")
    })?;
    crate::ai_file::set_tool(&path, tool.name())?;
    Ok(format!("reports are now written with {} (saved in {}).", tool.label(), path.display()))
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn enter_takes_the_first_and_a_number_its_tool() {
        assert_eq!(pick("\n", 3), Some(0));
        assert_eq!(pick(" 2 \n", 3), Some(1));
        assert_eq!(pick("4", 3), None);
        assert_eq!(pick("0", 3), None);
        assert_eq!(pick("codex", 3), None);
    }

    #[test]
    fn asking_lists_the_tools_and_asks_again_after_a_wrong_answer() {
        let tools = [AiTool::Claude, AiTool::Agy];
        let mut out = Vec::new();
        let tool = ask(&tools, &mut "9\n2\n".as_bytes(), &mut out).unwrap();
        assert_eq!(tool, AiTool::Agy);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("1. Claude Code (claude)") && text.contains("2. Antigravity (agy)"));
        assert_eq!(text.matches("Choose 1-2 [1]: ").count(), 2, "{text}");
    }

    #[test]
    fn no_answer_takes_the_first() {
        let tool = ask(&[AiTool::Codex, AiTool::Agy], &mut "".as_bytes(), &mut Vec::new());
        assert_eq!(tool.unwrap(), AiTool::Codex);
    }

    #[test]
    fn a_name_that_is_not_a_tool_is_refused() {
        let err = chosen("anthropic").unwrap_err();
        assert!(err.to_string().contains("not an AI tool"), "{err}");
    }
}
