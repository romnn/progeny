//! Writing a generated crate out and compiling it.
//!
//! "The generated crate compiles" is the assertion that makes the type model's decisions real: a
//! `Box` in the wrong place, an identifier that is a keyword, a recursive type alias — none of them
//! are visible in a model comparison, and all of them are loud here. rustc is the reference
//! implementation of "is this Rust", and reimplementing its opinion would be the wrong kind of
//! thorough.
//!
//! The library performs no I/O, so this is where the filesystem gets involved: `progeny::generate`
//! hands back paths and strings, and xtask decides where they land.

use std::process::Command;

use camino::{Utf8Path, Utf8PathBuf};
use color_eyre::eyre::{self, WrapErr, bail};
use proc_macro2::TokenStream;
use progeny::Output;

/// Where generated crates are written for compiling.
///
/// Under `target/`, so it is already ignored, and outside the workspace's member globs so cargo does
/// not try to build them as part of it.
pub fn scratch_root() -> Utf8PathBuf {
    crate::paths::workspace_root().join("target/generated")
}

/// A shared target directory, so the dependencies are compiled once rather than once per document.
pub fn shared_target() -> Utf8PathBuf {
    target_for(0)
}

/// The target directory of one worker slot of a gate that compiles several crates at once.
///
/// Cargo locks a target directory for a whole build, so two compiles sharing one take turns.
/// Each slot has its own, and slot 0 is the one every serial gate shares.
pub fn target_for(slot: usize) -> Utf8PathBuf {
    match slot {
        0 => scratch_root().join("target"),
        _ => scratch_root().join(format!("target-{slot}")),
    }
}

/// A cargo invocation over a generated crate, set up the way every gate here needs it.
///
/// One build job, and that is the load-bearing part. `cloudflare`'s library alone needs about
/// 9 GiB of rustc through the hand-written path and 14.7 GiB through the derive
/// (`corpus/baseline.toml`), and `--all-targets` compiles that same source a second time as a test
/// binary — two units cargo is free to run at once, which doubles the peak. A 16 GiB CI runner does
/// not survive that: it dies mid-compile with no diagnostic, because the process that would have
/// printed one is the one that was killed. Serialised, the peak is one unit's.
///
/// Set here rather than at each call site because the rule is about what the corpus holds, not
/// about which gate is asking, and a gate added later would otherwise reintroduce the failure by
/// omission.
pub fn cargo(directory: &Utf8Path) -> Command {
    cargo_in(directory, 0)
}

/// [`cargo`], building into the target directory of one worker slot ([`target_for`]).
pub fn cargo_in(directory: &Utf8Path, slot: usize) -> Command {
    let mut command = Command::new("cargo");
    command
        .current_dir(directory)
        // The shared dependency cache: `serde`, `reqwest` and `axum` are compiled once per slot
        // for the whole corpus rather than once per document.
        .env("CARGO_TARGET_DIR", target_for(slot))
        .env("CARGO_BUILD_JOBS", "1")
        // The generated crate is checked as itself, not through this workspace's lint policy:
        // neither its flags nor a Clippy configuration directory that overrides the empty one
        // `write` puts beside the crate.
        .env_remove("RUSTFLAGS")
        .env_remove("CLIPPY_CONF_DIR");
    command
}

/// Remove a generated crate's own build from its slot's target directory, keeping the
/// dependencies the documents share.
///
/// A document's build is used once, and the largest run to gigabytes.
/// Kept, every document's build stays in the one target directory a gate shares, so a gate over
/// the whole corpus fills a hosted runner's disk before it is through, and so does the next gate
/// to build there.
/// The toolchain has to be the one that built it, because cargo releases lay a target directory
/// out differently.
pub fn clean(directory: &Utf8Path, slot: usize, toolchain: Option<&str>) -> eyre::Result<()> {
    let cargo = || {
        let mut command = cargo_in(directory, slot);
        if let Some(toolchain) = toolchain {
            command.env("RUSTUP_TOOLCHAIN", toolchain);
        }
        command
    };
    let metadata = cargo()
        .args(["metadata", "--quiet", "--no-deps", "--format-version", "1"])
        .output()
        .wrap_err_with(|| format!("reading the packages in {directory}"))?;
    if !metadata.status.success() {
        bail!(
            "cargo metadata failed in {directory}: {}",
            String::from_utf8_lossy(&metadata.stderr)
        );
    }
    let metadata: serde_json::Value = serde_json::from_slice(&metadata.stdout)
        .wrap_err_with(|| format!("parsing the packages in {directory}"))?;
    let packages: Vec<&str> = metadata
        .get("packages")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|package| package.get("name").and_then(serde_json::Value::as_str))
        .collect();
    // Without a package, `cargo clean` would remove the shared dependencies as well.
    if packages.is_empty() {
        bail!("cargo metadata names no package in {directory}");
    }
    let mut command = cargo();
    command.args(["clean", "--quiet"]);
    for package in packages {
        command.args(["-p", package]);
    }
    let status = command
        .status()
        .wrap_err_with(|| format!("cleaning the build of {directory}"))?;
    if !status.success() {
        bail!("cargo clean failed in {directory}");
    }
    Ok(())
}

/// Format a Rust file xtask writes beside a generated crate.
///
/// Parsed as a whole file first, so a malformed rendering fails here and names the file and the
/// corpus subject, rather than surfacing as a compile error in a crate nobody wrote by hand.
pub fn rust_source(tokens: TokenStream, file: &str, subject: &str) -> eyre::Result<String> {
    let parsed = syn::parse2::<syn::File>(tokens)
        .wrap_err_with(|| format!("rendering {file} for {subject}"))?;
    Ok(prettyplease::unparse(&parsed))
}

/// Write a generated crate into the scratch area and return its directory.
pub fn write(name: &str, output: &Output) -> eyre::Result<Utf8PathBuf> {
    let directory = scratch_root().join(name);
    // A stale file from a previous run with different contents would compile as part of this one.
    if directory.exists() {
        std::fs::remove_dir_all(&directory).wrap_err_with(|| format!("clearing {directory}"))?;
    }
    for (path, contents) in &output.files {
        let full = directory.join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).wrap_err_with(|| format!("creating {parent}"))?;
        }
        let contents = if path == Utf8Path::new("Cargo.toml") {
            detached_manifest(contents)
        } else {
            contents.clone()
        };
        std::fs::write(&full, contents).wrap_err_with(|| format!("writing {full}"))?;
    }
    // Clippy reads the nearest `clippy.toml` above a crate, which for the scratch crate is this
    // repository's, so it would refuse what the generator's own policy refuses, such as the
    // `HashMap` a configuration chose.
    // An empty one lints the crate the way a consumer with no configuration of its own does.
    let clippy = directory.join("clippy.toml");
    std::fs::write(&clippy, "").wrap_err_with(|| format!("writing {clippy}"))?;
    Ok(directory)
}

fn detached_manifest(contents: &str) -> String {
    if contents.lines().any(|line| line.trim() == "[workspace]") {
        return contents.to_owned();
    }
    // The scratch crate sits inside this repository's directory tree, so cargo would try to read it
    // as a workspace member. An empty table detaches it. A generated workspace already carries its
    // own table, and a duplicate would make that manifest invalid.
    indoc::formatdoc! {"
        {contents}
        [workspace]
    "}
}

/// Append the wire harness's test dependencies and write its integration test.
///
/// A generated crate has no business declaring a runtime or a socket — those are the consumer's
/// choices — so the gates that stand a server up (`example`, `probe`) append their shared harness
/// and runtime here. One copy on purpose: when the generated servers start needing another Tokio
/// feature, both gates move together, where a copy updated in one once meant the other failing to
/// compile and reporting it as a *product* verdict — "the two halves disagree on the wire" — from
/// a harness defect.
pub fn write_wire_test(directory: &Utf8Path, file_name: &str, source: &str) -> eyre::Result<()> {
    let manifest = directory.join("Cargo.toml");
    let existing =
        std::fs::read_to_string(&manifest).wrap_err_with(|| format!("reading {manifest}"))?;
    std::fs::write(
        &manifest,
        indoc::formatdoc! {r#"
            {existing}
            [dev-dependencies]
            color-eyre = "0.6"
            futures-util = "0.3"
            indoc = "2"
            tempfile = "3"
            test-util = {{ path = "../../../crates/test-util" }}
            tokio = {{ version = "1", features = ["rt-multi-thread", "macros", "net", "io-util"] }}
        "#},
    )
    .wrap_err_with(|| format!("writing {manifest}"))?;

    let tests = directory.join("tests");
    std::fs::create_dir_all(&tests).wrap_err_with(|| format!("creating {tests}"))?;
    let file = tests.join(file_name);
    std::fs::write(&file, source).wrap_err_with(|| format!("writing {file}"))?;
    Ok(())
}

/// Append the shared synchronous test harness and write an integration test.
///
/// `serde_json` is declared with `raw_value`, which the payload comparison walks JSON text with.
/// Cargo unifies the feature into the generated crate's own `serde_json`.
/// Beyond adding a type, it changes only how a `Value` reads an object keyed by `serde_json`'s
/// private raw-value marker, which no document's payload is expected to carry.
pub fn write_test(directory: &Utf8Path, file_name: &str, source: &str) -> eyre::Result<()> {
    let manifest = directory.join("Cargo.toml");
    let existing =
        std::fs::read_to_string(&manifest).wrap_err_with(|| format!("reading {manifest}"))?;
    std::fs::write(
        &manifest,
        indoc::formatdoc! {r#"
            {existing}
            [dev-dependencies]
            color-eyre = "0.6"
            serde_json = {{ version = "1", features = ["raw_value"] }}
            test-util = {{ path = "../../../crates/test-util" }}
        "#},
    )
    .wrap_err_with(|| format!("writing {manifest}"))?;

    let tests = directory.join("tests");
    std::fs::create_dir_all(&tests).wrap_err_with(|| format!("creating {tests}"))?;
    let file = tests.join(file_name);
    std::fs::write(&file, source).wrap_err_with(|| format!("writing {file}"))?;
    Ok(())
}

/// What compiling a generated crate found.
pub struct Compiled {
    pub ok: bool,
    /// The first few lines of what rustc said, when it said anything.
    ///
    /// One line per failing feature selection under the feature matrix, each led by its flags.
    pub complaint: String,
}

/// The features a generated crate compiles its client and server behind.
const EDGE_FEATURES: [&str; 2] = ["client", "server"];

/// A cargo feature selection a generated crate is checked under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Features {
    /// Every feature the crate declares.
    All,
    /// None at all, which leaves the shared types alone.
    NoDefault,
    /// One edge feature over no defaults.
    Only(&'static str),
}

impl Features {
    /// The cargo flags that select these features.
    fn args(self) -> Vec<&'static str> {
        match self {
            // The client module sits behind a cargo feature so a consumer of the shared types
            // alone does not compile an HTTP stack.
            // Without this the gate would check everything *except* the half of the output that
            // has a network protocol in it.
            Self::All => vec!["--all-features"],
            Self::NoDefault => vec!["--no-default-features"],
            Self::Only(feature) => vec!["--no-default-features", "--features", feature],
        }
    }
}

/// The feature selections the feature matrix checks a generated crate under.
///
/// All features, none, and each edge feature alone, read from the `[features]` table of the
/// emitted manifest: a document whose server is omitted declares no `server` feature, so it gets
/// no leg for one.
/// A consumer that turns an edge off compiles code no `--all-features` build ever sees, such as a
/// type only that edge named, which is otherwise left unused.
pub fn feature_matrix(directory: &Utf8Path) -> eyre::Result<Vec<Features>> {
    let manifest = directory.join("Cargo.toml");
    let text =
        std::fs::read_to_string(&manifest).wrap_err_with(|| format!("reading {manifest}"))?;
    matrix_of(&manifest, &text)
}

fn matrix_of(manifest: &Utf8Path, text: &str) -> eyre::Result<Vec<Features>> {
    let parsed: toml::Table =
        toml::from_str(text).wrap_err_with(|| format!("parsing {manifest}"))?;
    if !parsed.contains_key("package") {
        bail!("{manifest} declares no package, and the feature matrix checks one crate");
    }
    let declared = parsed.get("features").and_then(toml::Value::as_table);
    let edges = EDGE_FEATURES
        .into_iter()
        .filter(|feature| declared.is_some_and(|features| features.contains_key(*feature)))
        .map(Features::Only);
    Ok([Features::All, Features::NoDefault]
        .into_iter()
        .chain(edges)
        .collect())
}

/// `cargo check` a generated crate under every selection of [`feature_matrix`].
///
/// Every leg runs, so one report names each selection that fails rather than the first.
pub fn check_matrix(
    directory: &Utf8Path,
    clippy: bool,
    slot: usize,
    toolchain: Option<&str>,
) -> eyre::Result<Compiled> {
    let mut complaints = Vec::new();
    for features in feature_matrix(directory)? {
        let compiled = check(directory, clippy, slot, features, toolchain)?;
        if !compiled.ok {
            complaints.push(format!(
                "{}: {}",
                features.args().join(" "),
                compiled.complaint
            ));
        }
    }
    Ok(Compiled {
        ok: complaints.is_empty(),
        complaint: complaints.join("\n"),
    })
}

/// `cargo check` a generated crate under one feature selection, in the target directory of a
/// worker slot, on the given rustup toolchain or else the one running xtask.
pub fn check(
    directory: &Utf8Path,
    clippy: bool,
    slot: usize,
    features: Features,
    toolchain: Option<&str>,
) -> eyre::Result<Compiled> {
    let mut command = cargo_in(directory, slot);
    if let Some(toolchain) = toolchain {
        // rustup reads this to pick the toolchain. It must be set here: rustup already put the
        // toolchain running xtask into xtask's environment, which the child would inherit.
        command.env("RUSTUP_TOOLCHAIN", toolchain);
    }
    command
        .arg(if clippy { "clippy" } else { "check" })
        .arg("--all-targets")
        .args(features.args())
        .arg("--quiet");
    if clippy {
        // Generated warnings are product defects a user sees, so they fail the gate.
        command.args(["--", "-D", "warnings"]);
    }
    let output = command
        .output()
        .wrap_err_with(|| format!("running cargo in {directory}"))?;
    if output.status.success() {
        return Ok(Compiled {
            ok: true,
            complaint: String::new(),
        });
    }
    let text = String::from_utf8_lossy(&output.stderr);
    // Errors before warnings, always. rustc prints them interleaved in source order, so a crate
    // with a warning near the top and an error near the bottom reports as four warnings — which
    // reads as "this compiles, with grumbling" and is the opposite of what happened.
    let lines = |prefix: &str| -> Vec<&str> {
        text.lines()
            .filter(|line| line.starts_with(prefix))
            .collect()
    };
    let complaint = lines("error")
        .into_iter()
        .chain(lines("warning"))
        .take(4)
        .collect::<Vec<_>>()
        .join("; ");
    Ok(Compiled {
        ok: false,
        complaint: if complaint.is_empty() {
            text.lines().take(4).collect::<Vec<_>>().join("; ")
        } else {
            complaint
        },
    })
}

/// Check that the tooling a compile gate needs is there before promising to run one.
pub fn require_cargo() -> eyre::Result<()> {
    let found = Command::new("cargo")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !found {
        bail!("`cargo` is not on the path, so generated crates cannot be compiled");
    }
    Ok(())
}

#[cfg(test)]
mod integration_tests {
    use color_eyre::eyre;

    #[test_util::test]
    fn deprecated_union_conversions_compile_and_public_uses_warn() {
        let document = indoc::indoc! {r##"
            openapi: "3.1.0"
            info: {title: Deprecated union, version: "1.0"}
            paths:
              /events:
                post:
                  operationId: postEvent
                  requestBody:
                    content:
                      application/json:
                        schema: {$ref: "#/components/schemas/Event"}
                  responses:
                    "200":
                      description: Accepted
                      content:
                        application/json:
                          schema: {$ref: "#/components/schemas/Event"}
            components:
              schemas:
                Event:
                  deprecated: true
                  discriminator: {propertyName: kind}
                  oneOf:
                    - $ref: "#/components/schemas/Started"
                    - $ref: "#/components/schemas/Stopped"
                Started:
                  type: object
                  required: [kind, id]
                  properties:
                    kind: {type: string, const: Started}
                    id: {type: integer}
                Stopped:
                  type: object
                  required: [kind]
                  properties:
                    kind: {type: string, const: Stopped}
        "##};
        let mut config = progeny::Config::default();
        config.package.name = "deprecated-union".to_owned();
        config.emit.client = false;
        config.emit.server = false;
        let output = progeny::generate(document.as_bytes(), &config)?;
        let directory = super::write("deprecated-union", &output)?;
        let check = |target: &[&str]| -> eyre::Result<()> {
            let checked = super::cargo(&directory)
                .args(["check", "--quiet"])
                .args(target)
                .env_remove("CARGO_ENCODED_RUSTFLAGS")
                .env(
                    "RUSTFLAGS",
                    "-D deprecated -D unfulfilled_lint_expectations",
                )
                .output()?;
            assert!(
                checked.status.success(),
                "cargo check {target:?}: {}",
                String::from_utf8_lossy(&checked.stderr)
            );
            Ok(())
        };
        check(&["--lib"])?;

        // Each expectation fails compilation if its public use stops triggering a warning.
        let consumer = indoc::indoc! {r#"
            fn main() {
                #[expect(deprecated, reason = "check the public strict type")]
                let _: Option<deprecated_union::types::Event> = None;
                #[expect(deprecated, reason = "check the public strict variant")]
                let _ = deprecated_union::types::Event::Unknown;
                #[expect(deprecated, reason = "check the public read type")]
                let _: Option<deprecated_union::types::read::Event> = None;
                #[expect(deprecated, reason = "check the public read variant")]
                let _ = deprecated_union::types::read::Event::Unknown;
            }
        "#};
        let binaries = directory.join("src/bin");
        std::fs::create_dir_all(&binaries)?;
        std::fs::write(binaries.join("downstream.rs"), consumer)?;
        check(&["--bin", "downstream"])?;
    }
}

#[cfg(test)]
mod tests {
    use camino::Utf8Path;
    use color_eyre::eyre;

    use super::Features;

    /// The job count is what stands between the compile gates and a runner that dies without
    /// saying why, so it is asserted rather than trusted to survive the next edit here.
    #[test]
    fn a_generated_crate_is_compiled_one_job_at_a_time() {
        let command = super::cargo(Utf8Path::new("."));
        let jobs = command
            .get_envs()
            .find(|(key, _)| *key == std::ffi::OsStr::new("CARGO_BUILD_JOBS"))
            .and_then(|(_, value)| value);
        assert_eq!(jobs, Some(std::ffi::OsStr::new("1")));
    }

    /// A leg per edge feature the manifest declares, and none for one it does not, so a crate
    /// generated without a server is never asked to build one.
    #[test_util::test]
    fn the_feature_matrix_has_a_leg_per_declared_edge_feature() {
        let manifest = Utf8Path::new("Cargo.toml");
        let both = indoc::indoc! {r#"
            [package]
            name = "api"

            [features]
            default = ["client", "server", "rustls"]
            client = ["dep:reqwest"]
            server = ["dep:axum", "dep:tokio"]
            rustls = ["reqwest?/rustls"]
        "#};
        assert_eq!(
            super::matrix_of(manifest, both)?,
            [
                Features::All,
                Features::NoDefault,
                Features::Only("client"),
                Features::Only("server"),
            ]
        );

        let client_only = indoc::indoc! {r#"
            [package]
            name = "api"

            [features]
            default = ["client"]
            client = ["dep:reqwest"]
        "#};
        assert_eq!(
            super::matrix_of(manifest, client_only)?,
            [Features::All, Features::NoDefault, Features::Only("client")]
        );

        // A types-only crate declares no features at all, and still builds without its defaults.
        let types_only = indoc::indoc! {r#"
            [package]
            name = "api"
        "#};
        assert_eq!(
            super::matrix_of(manifest, types_only)?,
            [Features::All, Features::NoDefault]
        );
    }

    /// A workspace has no crate-level features to vary, so the matrix refuses it rather than
    /// passing a check that selected nothing.
    #[test]
    fn the_feature_matrix_refuses_a_workspace() {
        let workspace = indoc::indoc! {r#"
            [workspace]
            members = ["api-types", "api-client"]
        "#};
        assert!(super::matrix_of(Utf8Path::new("Cargo.toml"), workspace).is_err());
    }

    #[test]
    fn an_emitted_workspace_is_not_given_a_second_workspace_table() {
        let manifest = indoc::indoc! {r#"
            [workspace]
            members = ["types"]
        "#};
        assert_eq!(super::detached_manifest(manifest), manifest);
        assert_eq!(
            super::detached_manifest(indoc::indoc! {r#"
                [package]
                name = "api"
            "#})
            .matches("[workspace]")
            .count(),
            1
        );
    }
}
