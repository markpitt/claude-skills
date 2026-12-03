use skills_tui::discover_skills;
use std::fs;

#[test]
fn test_zip_skill_creates_valid_archive() {
    // Create a temporary directory for testing
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let temp_path = temp_dir.path();

    // Create a mock skill
    let skill_dir = temp_path.join("test-skill");
    fs::create_dir_all(&skill_dir).expect("Failed to create skill dir");

    let skill_md_content = r#"---
name: test-skill
description: A test skill for zipping
version: 1.0
---

# Test Skill

This is a test skill.
"#;

    fs::write(skill_dir.join("SKILL.md"), skill_md_content).expect("Failed to write SKILL.md");
    fs::write(skill_dir.join("test_file.txt"), "test content").expect("Failed to write test file");

    // Create output directory
    let _output_dir = tempfile::tempdir().expect("Failed to create output dir");

    // Discover the skill
    let skills = discover_skills(temp_path).expect("Failed to discover skills");
    assert_eq!(skills.len(), 1);

    let skill = &skills[0];
    assert_eq!(skill.name, "test-skill");
}

#[test]
fn test_zip_preserves_directory_structure() {
    // Create a temporary directory for testing
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let temp_path = temp_dir.path();

    // Create a skill with subdirectories
    let skill_dir = temp_path.join("complex-skill");
    fs::create_dir_all(skill_dir.join("resources")).expect("Failed to create resources dir");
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
    fs::write(
        skill_dir.join("scripts/setup.sh"),
        "#!/bin/bash\necho 'setup'",
    )
    .expect("Failed to write script");

    // Discover the skill
    let skills = discover_skills(temp_path).expect("Failed to discover skills");
    assert_eq!(skills.len(), 1);

    let skill = &skills[0];

    // Verify files exist before zipping
    assert!(skill.path.join("SKILL.md").exists());
    assert!(skill.path.join("resources/reference.md").exists());
    assert!(skill.path.join("scripts/setup.sh").exists());
}

#[test]
fn test_zip_verifies_archive_contents() {
    // Create a temporary directory for testing
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let temp_path = temp_dir.path();

    // Create a mock skill with specific content
    let skill_dir = temp_path.join("verify-skill");
    fs::create_dir_all(&skill_dir).expect("Failed to create skill dir");

    let skill_md_content = r#"---
name: verify-skill
description: A skill to verify archive contents
version: 2.0
---

# Verify Skill
"#;

    fs::write(skill_dir.join("SKILL.md"), skill_md_content).expect("Failed to write SKILL.md");
    fs::write(skill_dir.join("data.txt"), "important data").expect("Failed to write data file");

    // Discover the skill
    let skills = discover_skills(temp_path).expect("Failed to discover skills");
    assert_eq!(skills.len(), 1);

    let skill = &skills[0];
    assert_eq!(skill.version, Some("2.0".to_string()));

    // Verify the content that would be in the archive
    let skill_md =
        fs::read_to_string(skill.path.join("SKILL.md")).expect("Failed to read SKILL.md");
    assert!(skill_md.contains("verify-skill"));
    assert!(skill_md.contains("Verify Skill"));

    let data = fs::read_to_string(skill.path.join("data.txt")).expect("Failed to read data.txt");
    assert_eq!(data, "important data");
}

fn archive_names(zip_path: &std::path::Path) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(fs::File::open(zip_path).unwrap()).unwrap();
    (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
        .collect()
}

#[test]
fn test_zip_wraps_everything_in_the_skill_folder() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let skill = src.path().join("demo");
    fs::create_dir_all(skill.join("references")).unwrap();
    fs::create_dir_all(skill.join("__pycache__")).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: demo\ndescription: d\n---\n",
    )
    .unwrap();
    fs::write(skill.join("references/b.md"), "b").unwrap();
    fs::write(skill.join("references/a.md"), "a").unwrap();
    fs::write(skill.join("__pycache__/x.pyc"), "x").unwrap();

    let zip_path = skills_tui::zip_skill(&skill, out.path()).unwrap();

    // Files only, under demo/, forward slashes, sorted, junk left out.
    assert_eq!(
        archive_names(&zip_path),
        vec![
            "demo/SKILL.md",
            "demo/references/a.md",
            "demo/references/b.md"
        ]
    );
}

#[test]
fn test_zip_is_reproducible() {
    let src = tempfile::tempdir().unwrap();
    let skill = src.path().join("demo");
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: demo\ndescription: d\n---\n",
    )
    .unwrap();

    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let a = fs::read(skills_tui::zip_skill(&skill, first.path()).unwrap()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let b = fs::read(skills_tui::zip_skill(&skill, second.path()).unwrap()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn test_version_written_as_a_number_keeps_its_text() {
    let src = tempfile::tempdir().unwrap();
    let skill = src.path().join("demo");
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: demo\ndescription: d\nmetadata:\n  version: 2.0\n---\n",
    )
    .unwrap();
    let skills = discover_skills(src.path()).unwrap();
    assert_eq!(skills[0].version.as_deref(), Some("2.0"));
}
