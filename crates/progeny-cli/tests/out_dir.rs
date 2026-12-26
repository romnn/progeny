//! What a run does with files that are already in its output directory.

use std::path::{Path, PathBuf};
use std::process::Command;

use color_eyre::eyre;

/// An empty directory for the test called `name`, with a description beside it.
fn scratch(name: &str) -> eyre::Result<(PathBuf, PathBuf)> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if root.exists() {
        std::fs::remove_dir_all(&root)?;
    }
    let out_dir = root.join("out");
    std::fs::create_dir_all(out_dir.join("src"))?;
    let description = root.join("openapi.yaml");
    std::fs::write(
        &description,
        indoc::indoc! {"
            openapi: 3.1.0
            paths: {}
            components:
              schemas:
                Pet: {type: object, properties: {name: {type: string}}}
        "},
    )?;
    Ok((out_dir, description))
}

/// Whether the run succeeded, and what it said on standard error.
fn generate(description: &Path, out_dir: &Path) -> eyre::Result<(bool, String)> {
    let output = Command::new(env!("CARGO_BIN_EXE_progeny"))
        .arg(description)
        .arg("--out-dir")
        .arg(out_dir)
        .output()?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

#[test_util::test]
fn earlier_output_is_written_over() {
    let (out_dir, description) = scratch("earlier-output")?;
    let (succeeded, said) = generate(&description, &out_dir)?;
    assert!(succeeded, "{said}");

    let types = out_dir.join("src/types.rs");
    std::fs::write(&types, "// Drifted.")?;
    let (succeeded, said) = generate(&description, &out_dir)?;
    assert!(succeeded, "{said}");
    assert!(std::fs::read_to_string(&types)?.contains("pub struct Pet"));
}

#[test_util::test]
fn a_project_of_its_own_stays_as_it_is() {
    let (out_dir, description) = scratch("own-project")?;
    let own = [
        ("Cargo.toml", "[package]\n"),
        ("src/types.rs", "// Mine.\n"),
    ];
    for (path, contents) in own {
        std::fs::write(out_dir.join(path), contents)?;
    }
    let (succeeded, said) = generate(&description, &out_dir)?;
    assert!(!succeeded);
    assert!(
        said.contains("Cargo.toml is not a file that progeny wrote"),
        "{said}"
    );
    for (path, contents) in own {
        assert_eq!(std::fs::read_to_string(out_dir.join(path))?, contents);
    }
    assert!(!out_dir.join("src/lib.rs").exists());
}
