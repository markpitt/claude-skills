use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::zip_handler::zip_skill;

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Failed to determine home directory")]
    NoHomeDir,

    #[error("Failed to copy skill")]
    CopyFailed,

    #[error("Anyhow error: {0}")]
    Other(#[from] anyhow::Error),
}

/// The personal skills directory Claude Code reads: `$CLAUDE_CONFIG_DIR/skills` when that is set,
/// otherwise `~/.claude/skills` on every platform.
///
/// Until 03/12/2026 this returned `~/.config/claude/skills` (the `directories` crate's config
/// path), which Claude Code never reads, so an installed skill was silently ignored (audit TUI-01).
pub fn get_claude_code_skills_dir() -> Result<PathBuf> {
    if let Some(config) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(config).join("skills"));
    }
    let home = directories::BaseDirs::new()
        .map(|d| d.home_dir().to_path_buf())
        .ok_or(InstallError::NoHomeDir)?;
    Ok(home.join(".claude").join("skills"))
}

/// Copies a directory recursively. Symlinks are skipped, not followed, so a link inside a skill
/// cannot copy files from elsewhere on the machine.
fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).context("Failed to create destination directory")?;

    for entry in fs::read_dir(src).context("Failed to read source directory")? {
        let entry = entry.context("Failed to read directory entry")?;
        let file_type = entry.file_type().context("Failed to read file type")?;
        let path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_all(&path, &dst_path)?;
        } else if file_type.is_file() {
            fs::copy(&path, &dst_path)
                .context(format!("Failed to copy file: {:?}", entry.file_name()))?;
        }
    }

    Ok(())
}

/// Installs a skill into the Claude Code skills directory (or `destination`), replacing any
/// earlier copy of the same skill whole, so files removed upstream do not linger.
///
/// The new copy is staged beside the target first, so a failed copy leaves the old one in place.
pub fn install_to_claude_code(skill_path: &Path, destination: Option<&Path>) -> Result<PathBuf> {
    let skill_name = skill_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow::anyhow!("Invalid skill path"))?;

    let dest_dir = match destination {
        Some(custom) => custom.to_path_buf(),
        None => get_claude_code_skills_dir()?,
    };
    fs::create_dir_all(&dest_dir).context("Failed to create skills directory")?;

    let skill_dest = dest_dir.join(skill_name);
    let staging = dest_dir.join(format!(".{}.installing", skill_name));
    if staging.exists() {
        fs::remove_dir_all(&staging).context("Failed to clear an earlier staging directory")?;
    }

    if let Err(e) = copy_dir_all(skill_path, &staging) {
        let _ = fs::remove_dir_all(&staging);
        return Err(e).context("Failed to copy skill");
    }
    if skill_dest.exists() {
        fs::remove_dir_all(&skill_dest).context("Failed to remove the earlier copy")?;
    }
    fs::rename(&staging, &skill_dest).context("Failed to move the skill into place")?;

    Ok(skill_dest)
}

/// Where a zip for Claude Desktop goes: the user's Downloads folder, or `./downloads` when the
/// platform has none.
pub fn desktop_output_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|d| d.download_dir().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("downloads"))
}

/// Prepares a skill for Claude Desktop, which installs skills by uploading a zip under Settings,
/// Capabilities, Skills. Writes `<skill>.zip` to `output` (or [`desktop_output_dir`]) and returns
/// its path. There is no file Claude Desktop reads skills from, so nothing more can be automated.
pub fn install_to_claude_desktop(skill_path: &Path, output: Option<&Path>) -> Result<PathBuf> {
    let out = output
        .map(Path::to_path_buf)
        .unwrap_or_else(desktop_output_dir);
    zip_skill(skill_path, &out)
}
