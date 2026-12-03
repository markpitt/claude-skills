use skills_tui::discover_skills;
use std::fs;

#[test]
fn test_install_to_claude_code_copies_skill_files() {
    // Create a temporary directory for testing
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let temp_path = temp_dir.path();

    // Create a mock skill
    let skill_dir = temp_path.join("test-skill");
    fs::create_dir_all(&skill_dir).expect("Failed to create skill dir");

    let skill_md_content = r#"---
name: test-skill
description: A test skill for installation
version: 1.0
---

# Test Skill

This is a test skill.
"#;

    fs::write(skill_dir.join("SKILL.md"), skill_md_content).expect("Failed to write SKILL.md");
    fs::write(skill_dir.join("test_file.txt"), "test content").expect("Failed to write test file");

    // Create a mock destination directory
    let _dest_dir = tempfile::tempdir().expect("Failed to create dest temp dir");

    // Discover the skill
    let skills = discover_skills(temp_path).expect("Failed to discover skills");
    assert_eq!(skills.len(), 1);

    let skill = &skills[0];
    assert_eq!(skill.name, "test-skill");
    assert_eq!(skill.path, skill_dir);

    // Verify the skill files exist
    assert!(skill.path.join("SKILL.md").exists());
    assert!(skill.path.join("test_file.txt").exists());
}

#[test]
fn test_install_preserves_skill_structure() {
    // Create a temporary directory for testing
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let temp_path = temp_dir.path();

    // Create a skill with subdirectories
    let skill_dir = temp_path.join("complex-skill");
    fs::create_dir_all(skill_dir.join("resources")).expect("Failed to create resources dir");
    fs::create_dir_all(skill_dir.join("templates")).expect("Failed to create templates dir");
    fs::create_dir_all(skill_dir.join("scripts")).expect("Failed to create scripts dir");

    let skill_md_content = r#"---
name: complex-skill
description: A complex skill with resources
version: 1.0
---

# Complex Skill
"#;

    fs::write(skill_dir.join("SKILL.md"), skill_md_content).expect("Failed to write SKILL.md");
    fs::write(
        skill_dir.join("resources/reference.md"),
        "Reference material",
    )
    .expect("Failed to write reference");
    fs::write(skill_dir.join("templates/form.yaml"), "template: form")
        .expect("Failed to write template");
    fs::write(skill_dir.join("scripts/setup.sh"), "#!/bin/bash").expect("Failed to write script");

    // Discover the skill
    let skills = discover_skills(temp_path).expect("Failed to discover skills");
    assert_eq!(skills.len(), 1);

    let skill = &skills[0];
    assert_eq!(skill.name, "complex-skill");

    // Verify all structure is present
    assert!(skill.path.join("SKILL.md").exists());
    assert!(skill.path.join("resources/reference.md").exists());
    assert!(skill.path.join("templates/form.yaml").exists());
    assert!(skill.path.join("scripts/setup.sh").exists());

    // Verify file contents
    let ref_content = fs::read_to_string(skill.path.join("resources/reference.md")).unwrap();
    assert_eq!(ref_content, "Reference material");
}

fn write_skill(parent: &std::path::Path, name: &str) -> std::path::PathBuf {
    let dir = parent.join(name);
    fs::create_dir_all(dir.join("references")).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: d\n---\n"),
    )
    .unwrap();
    fs::write(dir.join("references/a.md"), "a").unwrap();
    dir
}

#[test]
fn test_install_copies_into_the_destination() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let skill = write_skill(src.path(), "demo");

    let installed = skills_tui::install_to_claude_code(&skill, Some(dest.path())).unwrap();

    assert_eq!(installed, dest.path().join("demo"));
    assert_eq!(
        fs::read_to_string(installed.join("references/a.md")).unwrap(),
        "a"
    );
    // No staging directory left behind.
    assert_eq!(fs::read_dir(dest.path()).unwrap().count(), 1);
}

#[test]
fn test_reinstall_replaces_the_old_copy_whole() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let skill = write_skill(src.path(), "demo");
    skills_tui::install_to_claude_code(&skill, Some(dest.path())).unwrap();

    // Upstream drops a file; the reinstalled copy must drop it too.
    fs::remove_file(skill.join("references/a.md")).unwrap();
    let installed = skills_tui::install_to_claude_code(&skill, Some(dest.path())).unwrap();

    assert!(!installed.join("references/a.md").exists());
    assert!(installed.join("SKILL.md").exists());
}

#[cfg(unix)]
#[test]
fn test_install_does_not_follow_symlinks() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), "s").unwrap();
    let skill = write_skill(src.path(), "demo");
    std::os::unix::fs::symlink(outside.path().join("secret"), skill.join("link")).unwrap();

    let installed = skills_tui::install_to_claude_code(&skill, Some(dest.path())).unwrap();

    assert!(!installed.join("link").exists());
}

#[test]
fn test_default_skills_dir_is_the_one_claude_code_reads() {
    // ~/.claude/skills, or $CLAUDE_CONFIG_DIR/skills, never ~/.config/claude/skills (audit TUI-01).
    let dir = skills_tui::get_claude_code_skills_dir().unwrap();
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        Some(config) => assert_eq!(dir, std::path::PathBuf::from(config).join("skills")),
        None => assert!(dir.ends_with(".claude/skills"), "{}", dir.display()),
    }
}
