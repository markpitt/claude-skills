use anyhow::{Context, Result};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// Names never worth shipping in a skill archive, matching scripts/package_skills.py.
const EXCLUDED: &[&str] = &[".DS_Store", "Thumbs.db", "__pycache__", ".git"];

/// Creates `<output_path>/<skill>.zip` holding `<skill>/...`, the layout Claude Desktop's upload
/// and `unzip -d ~/.claude/skills/` both expect.
///
/// Entries are sorted, use forward slashes on every platform, carry a fixed 1980 timestamp and
/// are deflated, so the same skill gives the same bytes. Symlinks are skipped rather than
/// followed, so a link cannot pull files from outside the skill into the archive (audit TUI-01).
pub fn zip_skill(skill_path: &Path, output_path: &Path) -> Result<PathBuf> {
    let skill_name = skill_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow::anyhow!("Invalid skill path"))?;

    std::fs::create_dir_all(output_path).context("Failed to create output directory")?;

    let zip_path = output_path.join(format!("{}.zip", skill_name));
    let zip_file =
        File::create(&zip_path).context(format!("Failed to create zip file: {:?}", zip_path))?;

    let mut zip = ZipWriter::new(zip_file);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);

    let walker = WalkDir::new(skill_path)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0
                || !e
                    .file_name()
                    .to_str()
                    .is_some_and(|n| EXCLUDED.contains(&n))
        });

    for entry in walker {
        let entry = entry.context("Failed to walk the skill directory")?;
        if !entry.file_type().is_file() {
            continue;
        }
        let relative = entry
            .path()
            .strip_prefix(skill_path)
            .context("Failed to get relative path")?;
        let parts: Vec<String> = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let name = format!("{}/{}", skill_name, parts.join("/"));

        zip.start_file(name, options)
            .context("Failed to add file to zip")?;
        let contents = std::fs::read(entry.path())
            .context(format!("Failed to read file: {:?}", entry.path()))?;
        zip.write_all(&contents)
            .context("Failed to write file contents to zip")?;
    }

    zip.finish().context("Failed to finalize zip file")?;

    Ok(zip_path)
}
