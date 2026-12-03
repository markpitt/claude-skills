use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Represents a Claude Skill with metadata from SKILL.md
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub version: Option<String>,
    pub path: PathBuf,
    /// Source feed name (e.g., "local", "official", "community")
    #[serde(default)]
    pub source: String,
}

/// Frontmatter metadata from SKILL.md. Unknown keys (license, allowed-tools, ...) are ignored.
#[derive(Debug, Deserialize)]
struct SkillFrontmatter {
    name: String,
    description: String,
    /// Older skills put the version at the top level; the spec puts it under `metadata`.
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    metadata: Option<Metadata>,
}

#[derive(Debug, Default, Deserialize)]
struct Metadata {
    #[serde(default)]
    version: Option<String>,
}

impl SkillFrontmatter {
    fn version(self) -> (String, String, Option<String>) {
        let version = self.metadata.and_then(|m| m.version).or(self.version);
        (self.name, self.description, version)
    }
}

/// Discovers all skills in a given directory
pub fn discover_skills(base_path: &Path) -> Result<Vec<Skill>> {
    let mut skills = Vec::new();

    // Iterate through all subdirectories
    for entry in WalkDir::new(base_path)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();

        // Only check direct subdirectories
        if path.is_dir() && entry.depth() == 1 {
            let skill_md_path = path.join("SKILL.md");

            if skill_md_path.exists() {
                match parse_skill(&skill_md_path, path.to_path_buf()) {
                    Ok(skill) => skills.push(skill),
                    Err(e) => eprintln!("Warning: Failed to parse skill at {:?}: {}", path, e),
                }
            }
        }
    }

    // Sort by name for consistent output
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

/// Parses a SKILL.md file and extracts metadata
fn parse_skill(skill_md_path: &Path, path: PathBuf) -> Result<Skill> {
    parse_skill_with_source(skill_md_path, path, "local".to_string())
}

/// Parses a SKILL.md file and extracts metadata with source information
fn parse_skill_with_source(skill_md_path: &Path, path: PathBuf, source: String) -> Result<Skill> {
    let content = fs::read_to_string(skill_md_path).context("Failed to read SKILL.md")?;

    // Extract frontmatter
    let frontmatter =
        extract_frontmatter(&content).context("Failed to extract frontmatter from SKILL.md")?;

    let (name, description, version) = frontmatter.version();
    Ok(Skill {
        name,
        // A folded description keeps its line breaks; the details pane wraps it itself.
        description: description.split_whitespace().collect::<Vec<_>>().join(" "),
        version,
        path,
        source,
    })
}

/// Discovers skills from multiple sources (local directory + feeds)
pub fn discover_skills_from_sources(sources: Vec<(String, PathBuf)>) -> Result<Vec<Skill>> {
    let mut skills = Vec::new();

    for (source, path) in sources {
        let skill_md_path = path.join("SKILL.md");
        if skill_md_path.exists() {
            match parse_skill_with_source(&skill_md_path, path, source) {
                Ok(skill) => skills.push(skill),
                Err(e) => eprintln!("Warning: Failed to parse skill: {}", e),
            }
        }
    }

    // Sort by name for consistent output
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

/// Extracts YAML frontmatter from a markdown file.
///
/// The delimiters are lines that are exactly `---` (CRLF tolerated). A `---` inside a value, or a
/// horizontal rule in the body, is not a delimiter (audit TUI-01, 03/12/2026).
fn extract_frontmatter(content: &str) -> Result<SkillFrontmatter> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let lines: Vec<&str> = content.lines().collect();

    if lines.first().map(|l| l.trim_end()) != Some("---") {
        anyhow::bail!("No frontmatter found");
    }

    let end_index = lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, line)| line.trim_end() == "---")
        .map(|(i, _)| i)
        .context("Unclosed frontmatter")?;
    let frontmatter_str = lines[1..end_index].join("\n");

    let frontmatter: SkillFrontmatter =
        serde_saphyr::from_str(&frontmatter_str).context("Failed to parse YAML frontmatter")?;

    Ok(frontmatter)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(content: &str) -> (String, String, Option<String>) {
        extract_frontmatter(content).unwrap().version()
    }

    #[test]
    fn test_extract_frontmatter_valid() {
        let (name, description, version) = parse(
            "---\nname: test-skill\ndescription: A test skill\nversion: 1.5\n---\n\n# Content\n",
        );
        assert_eq!(name, "test-skill");
        assert_eq!(description, "A test skill");
        assert_eq!(version.as_deref(), Some("1.5"));
    }

    #[test]
    fn test_extract_frontmatter_without_version() {
        let (name, _, version) = parse("---\nname: test-skill\ndescription: A test skill\n---\n");
        assert_eq!(name, "test-skill");
        assert_eq!(version, None);
    }

    #[test]
    fn test_extract_frontmatter_invalid() {
        assert!(extract_frontmatter("# Content without frontmatter").is_err());
    }

    #[test]
    fn test_version_under_metadata_wins() {
        let (_, _, version) = parse(
            "---\nname: s\ndescription: d\nlicense: Apache-2.0\nmetadata:\n  version: \"2.1.0\"\n  author: someone\n---\n",
        );
        assert_eq!(version.as_deref(), Some("2.1.0"));
    }

    #[test]
    fn test_folded_description_and_crlf() {
        let (_, description, _) =
            parse("---\r\nname: s\r\ndescription: >\r\n  Does a thing --- carefully.\r\n  Use when asked.\r\n---\r\nBody\r\n");
        assert_eq!(
            description.trim(),
            "Does a thing --- carefully. Use when asked."
        );
    }

    #[test]
    fn test_dashes_inside_a_line_are_not_a_delimiter() {
        let (_, description, _) = parse("---\nname: s\ndescription: \"a --- b\"\n---\n---\n");
        assert_eq!(description, "a --- b");
    }

    #[test]
    fn test_first_line_must_be_exactly_the_delimiter() {
        assert!(extract_frontmatter("text ---\nname: s\ndescription: d\n---\n").is_err());
    }
}
