// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Writing `ai.tool` into a `nalufx.toml` and nothing else of it: the
//! file's other lines and comments stay as they were.

use crate::ai::TOOL_VAR;
use crate::error::CliError;
use nalufx_api::config_file::ConfigFile;
use std::path::Path;

/// Sets `[ai] tool = "<name>"` in the file at `path`, creating the file
/// (and its directory) if needed. The file is read back afterwards; if it
/// does not hold the new value, the old text is put back.
///
/// # Errors
///
/// [`CliError::Input`] if the file cannot be read, written or understood.
pub(crate) fn set_tool(path: &Path, name: &str) -> Result<(), CliError> {
    let old = read_if_there(path).map_err(|e| cannot_save(path, name, &e))?;
    let new = old.as_deref().map_or_else(|| fresh(name), |text| with_tool(text, name));
    write(path, &new).map_err(|e| cannot_save(path, name, &e))?;
    if ConfigFile::read(path).is_ok_and(|f| f.get(TOOL_VAR) == Some(name)) {
        return Ok(());
    }
    restore(path, old.as_deref());
    Err(cannot_save(path, name, &"the edited file would not read back"))
}

/// Why the choice could not be saved, and how to save it by hand.
fn cannot_save(path: &Path, name: &str, e: &dyn std::fmt::Display) -> CliError {
    CliError::input(
        format!("cannot save the choice in {}: {e}", path.display()),
        format!("add `[ai]` with `tool = \"{name}\"` to it by hand, or pass --config PATH"),
    )
}

/// Puts the file back as it was: its old text, or no file.
fn restore(path: &Path, old: Option<&str>) {
    let _ = match old {
        Some(text) => std::fs::write(path, text),
        None => std::fs::remove_file(path),
    };
}

/// The file's text, or `None` if there is no file.
fn read_if_there(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Writes `text` to `path`, creating its directory.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

/// A new file holding only the choice.
fn fresh(name: &str) -> String {
    format!(
        "# nalufx settings; `nalufx config check` shows every setting.\n\n[ai]\n# The AI tool `nalufx report` writes with: `nalufx ai use <tool>` changes it.\ntool = \"{name}\"\n"
    )
}

/// `text` with `[ai]`'s `tool` set to `name`: the line replaced, added
/// under an existing `[ai]`, or a new `[ai]` section at the end.
fn with_tool(text: &str, name: &str) -> String {
    let line = format!("tool = \"{name}\"");
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let Some(header) = lines.iter().position(|l| l.trim() == "[ai]") else {
        return with_section(text, &line);
    };
    let end = lines[header + 1..]
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .map_or(lines.len(), |i| header + 1 + i);
    match (header + 1..end).find(|&i| is_tool_key(&lines[i])) {
        Some(i) => lines[i] = line,
        None => lines.insert(header + 1, line),
    }
    lines.join("\n") + "\n"
}

/// `text` with a new `[ai]` section holding `line` at the end, after a
/// blank line.
fn with_section(text: &str, line: &str) -> String {
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.is_empty() && !out.ends_with("\n\n") {
        out.push('\n');
    }
    format!("{out}[ai]\n{line}\n")
}

/// Whether a line sets the `tool` key.
fn is_tool_key(line: &str) -> bool {
    line.trim_start().strip_prefix("tool").is_some_and(|rest| rest.trim_start().starts_with('='))
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn tool_of(text: &str) -> Option<String> {
        ConfigFile::parse(text).unwrap().get(TOOL_VAR).map(String::from)
    }

    /// Reading a directory is an error, not a missing file.
    #[test]
    fn an_unreadable_file_is_an_error_not_absent() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read_if_there(dir.path()).is_err());
        assert_eq!(read_if_there(&dir.path().join("absent.toml")).unwrap(), None);
    }

    /// A path with no directory part is written where it stands, and an
    /// empty one cannot be written at all.
    #[test]
    fn a_path_without_a_directory_is_written_as_is() {
        assert!(write(Path::new(""), "x").is_err());
    }

    /// Text that already ends in a blank line gets no second one.
    #[test]
    fn a_new_section_follows_one_blank_line() {
        assert_eq!(with_section("x = 1\n\n", "tool = \"agy\""), "x = 1\n\n[ai]\ntool = \"agy\"\n");
        assert_eq!(with_section("x = 1", "tool = \"agy\""), "x = 1\n\n[ai]\ntool = \"agy\"\n");
    }

    #[test]
    fn a_new_file_holds_the_choice() {
        assert_eq!(tool_of(&fresh("codex")).as_deref(), Some("codex"));
    }

    #[test]
    fn an_existing_choice_is_replaced_and_the_rest_kept() {
        let text = "# mine\n[server]\naddr = \"0.0.0.0:80\"\n\n[ai]\ntool = \"claude\" # old\n\n[log]\nformat = \"text\"\n";
        let out = with_tool(text, "agy");
        assert_eq!(tool_of(&out).as_deref(), Some("agy"));
        assert!(out.contains("# mine") && out.contains("format = \"text\""), "{out}");
        assert_eq!(out.matches("tool =").count(), 1, "{out}");
    }

    #[test]
    fn a_choice_is_added_to_an_empty_ai_section_or_a_new_one() {
        let under = with_tool("[ai]\n\n[log]\nformat = \"text\"\n", "codex");
        assert_eq!(tool_of(&under).as_deref(), Some("codex"));
        let appended = with_tool("[log]\nformat = \"text\"", "claude");
        assert_eq!(tool_of(&appended).as_deref(), Some("claude"));
        assert!(appended.starts_with("[log]\nformat = \"text\"\n\n[ai]\n"), "{appended:?}");
        assert_eq!(tool_of(&with_tool("", "claude")).as_deref(), Some("claude"));
    }

    #[test]
    fn a_key_that_only_starts_with_tool_is_left_alone() {
        assert!(is_tool_key("  tool= \"x\""));
        assert!(!is_tool_key("toolbox = 1"));
    }

    #[test]
    fn the_file_and_its_directory_are_created_then_updated() {
        let dir = std::env::temp_dir().join(format!("nalufx-ai-file-{}", std::process::id()));
        let path = dir.join("sub").join("nalufx.toml");
        set_tool(&path, "claude").unwrap();
        set_tool(&path, "codex").unwrap();
        let file = ConfigFile::read(&path).unwrap();
        assert_eq!(file.get(TOOL_VAR), Some("codex"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_that_would_not_parse_is_put_back() {
        let dir = std::env::temp_dir().join(format!("nalufx-ai-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("nalufx.toml");
        // An `ai` table written inline: the line edit cannot place a key
        // in it, so the result does not parse as one setting.
        let text = "ai = { tool = \"claude\" }\n";
        std::fs::write(&path, text).unwrap();
        assert!(set_tool(&path, "codex").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        let _ = std::fs::remove_dir_all(dir);
    }
}
