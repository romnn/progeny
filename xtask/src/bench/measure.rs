//! One repetition: run it in a fresh process, read what it cost, and judge whether it counts.
//!
//! The judging lives beside the measuring because both are statements about a single repetition —
//! whether the machine was quiet enough to start, whether the repetition got the processor once it
//! did, and whether memory was thin enough to make the peak a floor. What the *recorded* numbers
//! have to satisfy before they may be quoted is [`super::baseline`]'s question.

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;
use std::time::Duration;

use color_eyre::eyre::{self, ContextCompat, WrapErr, bail};

use camino::Utf8Path;

use super::Args;
use super::plan::Target;

/// What one repetition cost.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sample {
    pub(crate) cpu_seconds: f64,
    pub(crate) peak_rss_bytes: u64,
    pub(crate) load_before: f64,
    pub(crate) load_after: f64,
    /// Wall-clock seconds the repetition ran for, which is what decides how much of the load
    /// average it is answerable for itself.
    pub(crate) wall_seconds: f64,
    /// Whether free memory was thin enough that the peak is an underestimate.
    pub(crate) pressured: bool,
}

/// How much of its wall-clock time a repetition has to spend on a processor before it counts.
///
/// Deliberately loose. This is not a second load ceiling — [`super::baseline::discipline::MAX_LOAD`]
/// already refuses to *start* a repetition on a busy machine, and this catches only the machine
/// getting busy afterwards, which is the part the ceiling cannot see. Half means a repetition may
/// spend as much time waiting as running before anyone doubts it.
const MIN_PROGRESS: f64 = 0.5;

/// Load-average movement smaller than this is sampling noise, not evidence of new work.
const LOAD_NOISE: f64 = 0.5;

impl Sample {
    /// What fraction of a processor this repetition actually got.
    ///
    /// Above 1.0 whenever `rustc` threads inside its single job, which is common and fine: the
    /// number is only ever compared against a floor.
    pub(crate) fn progress(&self) -> f64 {
        if self.wall_seconds <= 0.0 {
            return f64::INFINITY;
        }
        self.cpu_seconds / self.wall_seconds
    }

    /// Whether something else was competing for the processor while this repetition ran.
    ///
    /// Asked **of the repetition, not of the machine**, and that is the whole correction. The rule
    /// used to compare the one-minute load average before and after against a flat 0.25 — but a
    /// repetition *is itself load*. That average is an exponentially weighted mean over sixty
    /// seconds, so a 21-second measurement raises it by about 0.3 unaided, and `okta` duly
    /// discarded four of six `derive` repetitions and **none** of its `hand-written` ones, the only
    /// difference between them being 21 seconds against 7. A filter that discards the slow
    /// variant's repetitions *because it is slow* biases the exact comparison this harness exists
    /// to make, in the direction of a larger apparent win.
    ///
    /// Processor starvation is visible from inside the measurement: wall-clock time runs away from
    /// CPU time. Memory-bandwidth contention can inflate both together, so the load average remains
    /// a second signal. The repetition's processor progress bounds the load it could have added
    /// itself; only a rise beyond that footprint and a sampling tolerance counts as external work.
    /// This keeps the 21-second derive case above while rejecting a run whose load jumped from 4.8
    /// to 24.7 around an otherwise fully occupied compiler.
    pub(crate) fn crowded(&self) -> bool {
        let progress = self.progress();
        let external_load = self.load_after - self.load_before > progress + LOAD_NOISE;
        progress < MIN_PROGRESS || external_load
    }
}

/// The measurements for one variant of one crate.
#[derive(Debug, Default)]
pub(super) struct Summary {
    pub(super) kept: Vec<Sample>,
    pub(super) discarded: usize,
    pub(super) pressured: usize,
}

impl Summary {
    pub(super) fn mean_cpu(&self) -> Option<f64> {
        let count = u32::try_from(self.kept.len()).ok()?;
        if count == 0 {
            return None;
        }
        let total: f64 = self.kept.iter().map(|sample| sample.cpu_seconds).sum();
        Some(total / f64::from(count))
    }

    pub(super) fn mean_rss(&self) -> Option<u64> {
        let count = u64::try_from(self.kept.len()).ok()?;
        if count == 0 {
            return None;
        }
        let total: u64 = self.kept.iter().map(|sample| sample.peak_rss_bytes).sum();
        Some(total / count)
    }

    pub(super) fn mean_wall(&self) -> Option<f64> {
        let count = u32::try_from(self.kept.len()).ok()?;
        if count == 0 {
            return None;
        }
        let total: f64 = self.kept.iter().map(|sample| sample.wall_seconds).sum();
        Some(total / f64::from(count))
    }

    /// The busiest a kept repetition started at.
    ///
    /// The worst rather than the first, which is what was recorded before: taking the first
    /// flatters a run whose *later* repetitions were the crowded ones, and it is the worst
    /// repetition that decides whether the mean is worth anything.
    pub(super) fn worst_load(&self) -> f64 {
        self.kept
            .iter()
            .map(|sample| sample.load_before)
            .fold(0.0, f64::max)
    }

    /// Difference between the cheapest and most expensive kept CPU sample, relative to the
    /// cheapest.
    pub(super) fn cpu_spread_percent(&self) -> f64 {
        let Some((minimum, maximum)) = self.cpu_range() else {
            return 0.0;
        };
        if minimum <= 0.0 {
            return f64::INFINITY;
        }
        (maximum - minimum) / minimum * 100.0
    }

    /// Absolute CPU difference between the cheapest and most expensive kept sample.
    pub(super) fn cpu_spread_seconds(&self) -> f64 {
        self.cpu_range()
            .map_or(0.0, |(minimum, maximum)| maximum - minimum)
    }

    fn cpu_range(&self) -> Option<(f64, f64)> {
        let minimum = self
            .kept
            .iter()
            .map(|sample| sample.cpu_seconds)
            .fold(f64::INFINITY, f64::min);
        let maximum = self
            .kept
            .iter()
            .map(|sample| sample.cpu_seconds)
            .fold(f64::NEG_INFINITY, f64::max);
        (minimum.is_finite() && maximum.is_finite()).then_some((minimum, maximum))
    }
}

/// Remove the target's own compiled output, keeping its dependencies built.
///
/// A cached crate measures nothing.
/// Package selection is mandatory in a generated workspace: cleaning one member and then checking
/// workspace defaults made alternating repetitions pay for different sets of crates.
fn clean(target: &Target) -> eyre::Result<()> {
    let cleaned = Command::new("cargo")
        .env("CARGO_TARGET_DIR", crate::generated::shared_target())
        .args(["clean", "--quiet", "-p", &target.package, "--manifest-path"])
        .arg(target.directory.join("Cargo.toml"))
        .status()
        .wrap_err("running cargo clean")?;
    if !cleaned.success() {
        bail!("cargo clean failed for {}", target.package);
    }
    Ok(())
}

/// What one compile of a target's library costs under valgrind, which no processor changes.
///
/// CPU time and peak RSS move with the runner's processor and the machine's state; these figures
/// do not, because valgrind runs the compiler on a synthetic CPU of its own and counts what it
/// executes and allocates.
#[derive(Debug)]
pub(crate) struct Profile {
    /// The instructions the compile executed, counted by cachegrind.
    pub(crate) instructions: u64,
    /// The most heap the compile held at once, its allocator's overhead included, from massif.
    pub(crate) peak_heap_bytes: u64,
    /// The heap the compile held on average over its instructions, from massif's snapshots.
    pub(crate) average_heap_bytes: u64,
}

/// Profile one compile of the target's library under cachegrind, then one under massif.
///
/// Only the rustc that compiles the target's own library runs under valgrind.
/// Cargo marks that invocation with `CARGO_PRIMARY_PACKAGE`, so its probes and any dependency it
/// builds stay native and outside the figures.
pub(super) fn profile(target: &Target, valgrind: &Utf8Path) -> eyre::Result<Profile> {
    let instructions = instructions_in(&under_valgrind(target, valgrind, "cachegrind")?)?;
    let (peak_heap_bytes, average_heap_bytes) =
        heap_in(&under_valgrind(target, valgrind, "massif")?)?;
    Ok(Profile {
        instructions,
        peak_heap_bytes,
        average_heap_bytes,
    })
}

/// Compile the target's library once, its rustc under the valgrind `tool`, and return what the
/// tool wrote.
fn under_valgrind(target: &Target, valgrind: &Utf8Path, tool: &str) -> eyre::Result<String> {
    let scratch = crate::generated::scratch_root();
    let wrapper = scratch.join("valgrind-rustc.sh");
    std::fs::write(&wrapper, VALGRIND_WRAPPER).wrap_err_with(|| format!("writing {wrapper}"))?;
    // Valgrind runs only on Unix, where cargo needs the wrapper to be executable.
    #[cfg(unix)]
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))
        .wrap_err_with(|| format!("making {wrapper} executable"))?;
    let out = scratch.join(tool).join(super::key_of(target));
    if out.exists() {
        std::fs::remove_dir_all(&out).wrap_err_with(|| format!("emptying {out}"))?;
    }
    std::fs::create_dir_all(&out).wrap_err_with(|| format!("creating {out}"))?;

    clean(target)?;
    let mut command = crate::generated::cargo(&target.directory);
    disable_incremental(&mut command);
    command
        .env("RUSTC_WRAPPER", &wrapper)
        .env("PROGENY_VALGRIND", valgrind)
        .env("PROGENY_VALGRIND_TOOL", tool)
        .env("PROGENY_VALGRIND_OUT", out.join(format!("{tool}.%p")))
        .args(["check", "--quiet", "--lib"]);
    select_package(
        &mut command,
        &target.package,
        &target.directory.join("Cargo.toml"),
    );
    let status = command
        .status()
        .wrap_err_with(|| format!("compiling {} under {tool}", target.directory))?;
    if !status.success() {
        bail!("`cargo check` under {tool} failed for {}", target.directory);
    }

    // One fresh output file proves the library was compiled once, rather than taken from a cache.
    let files: Vec<std::path::PathBuf> = std::fs::read_dir(&out)
        .wrap_err_with(|| format!("reading {out}"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    let [file] = files.as_slice() else {
        bail!(
            "expected one compile of {} under {tool}, found {} outputs in {out}",
            target.package,
            files.len()
        );
    };
    std::fs::read_to_string(file).wrap_err_with(|| format!("reading {}", file.display()))
}

/// Runs the rustc that compiles the library of the package cargo was asked for under a valgrind
/// tool, and every other rustc as it is.
///
/// Cargo marks the package's build script as primary too.
/// A build script always compiles as a binary, which `cargo check --lib` builds nothing else as, so
/// it is told apart by its crate type.
/// `-q` keeps valgrind's own messages off the compiler's stderr, which cargo reads as JSON, and
/// `--command-line-only` keeps a `.valgrindrc` or `VALGRIND_OPTS` from changing what is measured.
/// Cachegrind simulates no cache by default, so it counts instructions alone.
const VALGRIND_WRAPPER: &str = indoc::indoc! {r#"
    #!/bin/sh
    case " $* " in
        *" --crate-type bin "*) exec "$@" ;;
    esac
    if [ -n "$CARGO_PRIMARY_PACKAGE" ]; then
        exec "$PROGENY_VALGRIND" -q --command-line-only=yes --tool="$PROGENY_VALGRIND_TOOL" \
            --"$PROGENY_VALGRIND_TOOL"-out-file="$PROGENY_VALGRIND_OUT" "$@"
    fi
    exec "$@"
"#};

/// The instruction count on the `summary:` line of a cachegrind output file.
fn instructions_in(output: &str) -> eyre::Result<u64> {
    let count = output
        .lines()
        .find_map(|line| line.strip_prefix("summary:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|count| count.parse::<u64>().ok())
        .context("the cachegrind output has no summary line")?;
    if count == 0 {
        bail!("cachegrind counted no instructions");
    }
    Ok(count)
}

/// The peak and the average heap in a massif output file, each with its allocator overhead.
///
/// Massif's snapshots are taken at instruction counts, and each one's heap holds until the next,
/// so the average weighs a snapshot by the instructions until the following one.
/// It ends at the last snapshot massif kept, so it is an estimate over the snapshots rather than
/// over every instruction.
fn heap_in(output: &str) -> eyre::Result<(u64, u64)> {
    let mut snapshots: Vec<(u64, u64)> = Vec::new();
    let mut time = None;
    let mut heap = None;
    for line in output.lines() {
        let number = |prefix: &str| {
            line.strip_prefix(prefix)
                .and_then(|n| n.parse::<u64>().ok())
        };
        if let Some(at) = number("time=") {
            time = Some(at);
        } else if let Some(bytes) = number("mem_heap_B=") {
            heap = Some(bytes);
        } else if let Some(extra) = number("mem_heap_extra_B=")
            && let (Some(at), Some(bytes)) = (time.take(), heap.take())
        {
            snapshots.push((at, bytes + extra));
        }
    }
    let (Some(&(first, _)), Some(&(last, _))) = (snapshots.first(), snapshots.last()) else {
        bail!("the massif output has no snapshots");
    };
    let peak = snapshots.iter().map(|&(_, bytes)| bytes).max().unwrap_or(0);
    if last <= first || peak == 0 {
        bail!("massif recorded no heap over the compile");
    }
    let weighted: u128 = snapshots
        .iter()
        .zip(snapshots.iter().skip(1))
        .map(|(&(at, bytes), &(next, _))| u128::from(bytes) * u128::from(next - at))
        .sum();
    let average = u64::try_from(weighted / u128::from(last - first))
        .wrap_err("the average heap does not fit in 64 bits")?;
    Ok((peak, average))
}

/// Compile the crate once without measuring, so its dependencies are built and cached.
pub(super) fn warm_up(target: &Target) -> eyre::Result<()> {
    let mut command = crate::generated::cargo(&target.directory);
    disable_incremental(&mut command);
    command.args(["check", "--quiet", "--lib"]);
    select_package(
        &mut command,
        &target.package,
        &target.directory.join("Cargo.toml"),
    );
    let status = command
        .status()
        .wrap_err_with(|| format!("warming up {}", target.directory))?;
    if !status.success() {
        bail!(
            "`cargo check` failed for {} ({}); there is nothing to measure",
            target.subject,
            target.variant
        );
    }
    Ok(())
}

/// A-B-B-A: the second half of each pair of repetitions runs the variants in reverse.
pub(crate) fn order<'a>(variants: &[&'a str], rep: usize) -> Vec<&'a str> {
    let mut ordered = variants.to_vec();
    if rep % 2 == 1 {
        ordered.reverse();
    }
    ordered
}

pub(super) fn measure_once(target: &Target, args: &Args) -> eyre::Result<Sample> {
    wait_for_quiet(args.max_load, args.max_wait)?;
    clean(target)?;

    let available_before = available_memory();
    let load_before = load_average()?;
    let started = std::time::Instant::now();

    let runner = measuring_runner()?;
    // `--measure` takes the rest of the line, so the command follows it directly; a `--`
    // separator would be swallowed as its first value.
    let mut command = Command::new(runner);
    disable_incremental(&mut command);
    command
        .env("CARGO_TARGET_DIR", crate::generated::shared_target())
        .env_remove("RUSTFLAGS")
        .arg("bench-compile")
        .arg("--measure")
        .arg("cargo")
        .arg("check")
        .arg("--quiet")
        .arg("--lib")
        .arg("--jobs")
        .arg(args.jobs.to_string());
    select_package(
        &mut command,
        &target.package,
        &target.directory.join("Cargo.toml"),
    );
    let output = command.output().wrap_err("running the measuring process")?;
    if !output.status.success() {
        bail!(
            "the measuring process failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }

    let reported = String::from_utf8_lossy(&output.stdout);
    let reported: MeasuredCost = serde_json::from_str(reported.trim())
        .wrap_err_with(|| format!("reading the measurement: {reported}"))?;
    if !reported.ok {
        bail!(
            "`cargo check` failed for {}; there is nothing to measure",
            target.package
        );
    }

    let wall_seconds = started.elapsed().as_secs_f64();
    let load_after = load_average()?;
    // Peak RSS is only meaningful with headroom: under pressure the kernel reclaims and the
    // high-water mark reads low, so a "win" measured this way is an artefact.
    let pressured =
        available_before.is_some_and(|available| available < reported.peak_rss_bytes * 2);

    Ok(Sample {
        cpu_seconds: reported.cpu_seconds,
        peak_rss_bytes: reported.peak_rss_bytes,
        load_before,
        load_after,
        wall_seconds,
        pressured,
    })
}

fn disable_incremental(command: &mut Command) {
    command.env("CARGO_INCREMENTAL", "0");
}

fn select_package(command: &mut Command, package: &str, manifest: &camino::Utf8Path) {
    command
        .arg("-p")
        .arg(package)
        .arg("--manifest-path")
        .arg(manifest);
}

#[cfg_attr(
    target_os = "linux",
    expect(
        clippy::unnecessary_wraps,
        reason = "locating the executable can fail on every other platform"
    )
)]
fn measuring_runner() -> eyre::Result<std::path::PathBuf> {
    cfg_select! {
        // Cargo replaces the on-disk executable during a rebuild. A benchmark may wait for hours
        // before spawning its fresh measuring child, so the path returned by `current_exe` can
        // vanish in the meantime. `/proc/self/exe` opens the still-running image instead.
        target_os = "linux" => Ok(std::path::PathBuf::from("/proc/self/exe")),
        _ => std::env::current_exe().wrap_err("locating this executable"),
    }
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub(crate) struct MeasuredCost {
    pub(crate) cpu_seconds: f64,
    pub(crate) peak_rss_bytes: u64,
    pub(crate) ok: bool,
}

pub(crate) fn wait_for_quiet(max_load: f64, max_wait: u64) -> eyre::Result<()> {
    const INTERVAL: u64 = 10;
    let attempts = (max_wait * 60 / INTERVAL).max(1);
    for attempt in 0..attempts {
        let load = load_average()?;
        if load <= max_load {
            return Ok(());
        }
        // Every attempt would be noise and only the first would be silence: a wait measured in
        // hours should say it is still waiting, and roughly every ten minutes is enough for that.
        if attempt == 0 || attempt % 60 == 0 {
            println!("  waiting for the machine to go quiet (load {load:.2} > {max_load:.2})");
        }
        std::thread::sleep(Duration::from_secs(INTERVAL));
    }
    bail!(
        "the machine did not go quiet within {max_wait} minutes; timing on a busy machine measures \
         the machine"
    )
}

/// The one-minute load average.
pub(crate) fn load_average() -> eyre::Result<f64> {
    let first = load_average_word()?;
    first
        .parse()
        .wrap_err_with(|| format!("reading a load average from {first:?}"))
}

/// The first word of what the kernel reports: `/proc/loadavg` where there is a procfs.
///
/// macOS has no procfs, and there `sysctl` prints the three averages as `{ 1.23 4.56 7.89 }`.
/// A child process rather than `getloadavg`, because that is an FFI call and this workspace
/// forbids unsafe code.
fn load_average_word() -> eyre::Result<String> {
    cfg_select! {
        target_os = "macos" => {
            let output = Command::new("sysctl")
                .args(["-n", "vm.loadavg"])
                .output()
                .wrap_err("running `sysctl -n vm.loadavg`; load gating needs it")?;
            let text = String::from_utf8_lossy(&output.stdout);
            text.split_whitespace()
                .find(|word| *word != "{")
                .map(str::to_owned)
                .wrap_err("`vm.loadavg` was empty")
        }
        _ => {
            let text = std::fs::read_to_string("/proc/loadavg")
                .wrap_err("reading /proc/loadavg; load gating needs it")?;
            text.split_whitespace()
                .next()
                .map(str::to_owned)
                .wrap_err("/proc/loadavg was empty")
        }
    }
}

/// Memory the kernel believes is available, in bytes.
///
/// `None` where the kernel does not say so in `/proc/meminfo` — macOS among them — which turns
/// the pressure check off rather than guessing at a figure it would then trust.
pub(crate) fn available_memory() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text
        .lines()
        .find(|line| line.starts_with("MemAvailable:"))?;
    let kibibytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kibibytes * 1024)
}

/// Run one command and report what it and its descendants cost.
///
/// This runs in its own process on purpose: `getrusage(RUSAGE_CHILDREN)` reports a high-water mark
/// accumulated over the caller's whole life, so a runner that measured several repetitions itself
/// would report the largest earlier one forever.
pub(crate) fn measure_child(command: &[String]) -> eyre::Result<()> {
    cfg_select! {
        unix => {
            use nix::sys::resource::{UsageWho, getrusage};

            // Tolerate a `--` separator so the flag can also be driven by hand.
            let command = match command.split_first() {
                Some((first, rest)) if first == "--" => rest,
                _ => command,
            };
            let (program, arguments) = command
                .split_first()
                .wrap_err("--measure needs a command to run")?;

            let status = Command::new(program)
                .args(arguments)
                .status()
                .wrap_err_with(|| format!("running {program}"))?;

            let usage =
                getrusage(UsageWho::RUSAGE_CHILDREN).wrap_err("getrusage(RUSAGE_CHILDREN)")?;
            let user = duration_of(usage.user_time());
            let system = duration_of(usage.system_time());
            // `ru_maxrss` is in kibibytes on Linux and in bytes on macOS.
            let peak_kib = u64::try_from(usage.max_rss()).unwrap_or(0);
            let peak_rss_bytes = if cfg!(target_os = "macos") {
                peak_kib
            } else {
                peak_kib * 1024
            };

            let measured = MeasuredCost {
                cpu_seconds: user + system,
                peak_rss_bytes,
                ok: status.success(),
            };
            println!(
                "{}",
                serde_json::to_string(&measured).wrap_err("rendering the measurement")?
            );
            Ok(())
        }
        _ => {
            let _ = command;
            bail!(
                "measuring CPU time and peak resident set size needs getrusage, which this \
                 platform does not provide; run the benchmark on Linux or macOS"
            )
        }
    }
}

#[cfg(unix)]
fn duration_of(time: nix::sys::time::TimeVal) -> f64 {
    use nix::sys::time::TimeValLike;
    #[expect(
        clippy::cast_precision_loss,
        reason = "microseconds of CPU time; the loss begins after 285 years"
    )]
    let micros = time.num_microseconds() as f64;
    micros / 1_000_000.0
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre;

    use super::{Sample, Summary, heap_in, instructions_in, order};

    #[test]
    fn compile_measurements_disable_incremental_state() {
        let mut command = std::process::Command::new("cargo");
        super::disable_incremental(&mut command);
        let incremental = command
            .get_envs()
            .find(|(name, _)| *name == std::ffi::OsStr::new("CARGO_INCREMENTAL"))
            .and_then(|(_, value)| value);
        assert_eq!(incremental, Some(std::ffi::OsStr::new("0")));
    }

    #[test]
    fn workspace_measurements_select_exactly_one_package() {
        let mut command = std::process::Command::new("cargo");
        super::select_package(
            &mut command,
            "generated-client",
            camino::Utf8Path::new("/tmp/generated-client/Cargo.toml"),
        );
        let arguments: Vec<&std::ffi::OsStr> = command.get_args().collect();
        assert!(arguments.windows(2).any(|pair| pair
            == [
                std::ffi::OsStr::new("-p"),
                std::ffi::OsStr::new("generated-client")
            ]));
    }

    #[cfg(target_os = "linux")]
    #[test_util::test]
    fn the_measurement_runner_survives_the_on_disk_binary_being_replaced() {
        assert_eq!(
            super::measuring_runner()?,
            std::path::Path::new("/proc/self/exe")
        );
    }

    fn sample(cpu: f64, rss: u64, load_before: f64, load_after: f64) -> Sample {
        // Instant, so the repetition is answerable for none of the load rise and the tests below
        // read as statements about the machine rather than about the measurement.
        timed_sample(cpu, rss, load_before, load_after, 0.0)
    }

    fn timed_sample(
        cpu: f64,
        rss: u64,
        load_before: f64,
        load_after: f64,
        wall_seconds: f64,
    ) -> Sample {
        Sample {
            cpu_seconds: cpu,
            peak_rss_bytes: rss,
            load_before,
            load_after,
            wall_seconds,
            pressured: false,
        }
    }

    #[test]
    fn two_variants_run_abba() {
        let variants = ["a", "b"];
        assert_eq!(order(&variants, 0), ["a", "b"]);
        assert_eq!(order(&variants, 1), ["b", "a"]);
        assert_eq!(order(&variants, 2), ["a", "b"]);
        assert_eq!(order(&variants, 3), ["b", "a"]);
    }

    #[test]
    fn one_variant_is_just_repetitions() {
        assert_eq!(order(&["only"], 0), ["only"]);
        assert_eq!(order(&["only"], 1), ["only"]);
    }

    #[test]
    fn a_repetition_that_spent_its_time_waiting_is_crowded() {
        // Had the processor to itself: 20 CPU seconds in 21 wall seconds.
        assert!(!timed_sample(20.0, 1, 0.10, 0.20, 21.0).crowded());
        // Spent four fifths of its life off the processor.
        assert!(timed_sample(4.0, 1, 0.10, 0.20, 21.0).crowded());
        // `rustc` threading inside one job puts this above 1.0, which is not a problem.
        assert!(!timed_sample(30.0, 1, 0.10, 0.20, 21.0).crowded());
    }

    #[test]
    fn a_repetition_with_an_external_load_spike_is_crowded() {
        assert!(timed_sample(282.31, 1, 4.80, 24.71, 284.0).crowded());
    }

    /// A repetition is not discarded for its own footprint.
    ///
    /// The regression this pins actually happened: measuring `okta` threw away four of six `derive`
    /// repetitions and none of the `hand-written` ones, purely because `derive` takes 21 seconds
    /// against 7 and a 21-second process raises the one-minute load average by about 0.3 all by
    /// itself. Discarding the slow variant *for being slow* biases the comparison the harness
    /// exists to make, towards a bigger win.
    #[test]
    fn a_repetition_is_not_discarded_for_being_slow() {
        // The exact shape that was discarded: load rose 3.02 → 3.61 across a 21-second repetition
        // that was never actually starved. The long one and the short one are now judged alike.
        assert!(!timed_sample(21.3, 1, 3.02, 3.61, 22.0).crowded());
        assert!(!timed_sample(6.9, 1, 3.02, 3.61, 7.4).crowded());
    }

    #[test]
    fn a_summary_averages_only_what_it_kept() {
        let mut summary = Summary::default();
        assert_eq!(summary.mean_cpu(), None);
        summary.kept.push(sample(10.0, 1_000, 0.0, 0.0));
        summary.kept.push(sample(20.0, 3_000, 0.0, 0.0));
        summary.discarded = 7;
        assert_eq!(summary.mean_cpu(), Some(15.0));
        assert_eq!(summary.mean_rss(), Some(2_000));
    }

    #[test]
    fn the_recorded_load_is_the_worst_repetition_not_the_first() {
        let mut summary = Summary::default();
        summary.kept.push(sample(1.0, 1, 0.40, 0.45));
        summary.kept.push(sample(1.0, 1, 9.10, 9.20));
        summary.kept.push(sample(1.0, 1, 0.50, 0.55));
        // Recording 0.40 here would describe a run that spent a third of itself at load 9 as
        // having been taken on an idle machine.
        assert!((summary.worst_load() - 9.10).abs() < 1e-9);
        assert_ne!(
            crate::bench::baseline::shortfalls(summary.kept.len(), summary.worst_load(), false),
            Vec::<String>::new()
        );
    }

    #[test]
    fn no_kept_repetitions_is_not_an_idle_machine() {
        // `fold(0.0, max)` over nothing is 0.0, which would read as pristine. Nothing is written
        // for an empty summary — `mean_cpu` returns `None` first — and this pins that order.
        let summary = Summary::default();
        assert!((summary.worst_load() - 0.0).abs() < 1e-9);
        assert_eq!(summary.mean_cpu(), None);
    }

    /// The count is the first number on cachegrind's `summary:` line, and an output without one,
    /// or with nothing counted, is an error rather than a zero in the history.
    #[test_util::test]
    fn the_count_is_read_from_the_summary_line() -> eyre::Result<()> {
        let output = indoc::indoc! {"
            desc: I1 cache:         32768 B, 64 B, 8-way associative
            cmd: rustc --crate-name corpus_oxide --edition=2024 src/lib.rs
            events: Ir
            summary: 42849200346
        "};
        assert_eq!(instructions_in(output)?, 42_849_200_346);
        assert!(instructions_in("events: Ir\n").is_err());
        assert!(instructions_in("summary: 0\n").is_err());
        Ok(())
    }

    /// The peak is the largest snapshot, overhead included, and the average holds each snapshot
    /// until the next one: 100 bytes for 10 instructions, then 300 for 30, average 250.
    #[test_util::test]
    fn the_heap_is_read_from_the_snapshots() -> eyre::Result<()> {
        let output = indoc::indoc! {"
            snapshot=0
            time=0
            mem_heap_B=90
            mem_heap_extra_B=10
            mem_stacks_B=0
            snapshot=1
            time=10
            mem_heap_B=280
            mem_heap_extra_B=20
            mem_stacks_B=0
            snapshot=2
            time=40
            mem_heap_B=0
            mem_heap_extra_B=0
            mem_stacks_B=0
        "};
        assert_eq!(heap_in(output)?, (300, 250));
        assert!(heap_in("desc: (none)\n").is_err());
        Ok(())
    }
}
