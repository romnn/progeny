//! The same shell, reached as `cargo progeny`.
//!
//! cargo execs a subcommand as `cargo-progeny progeny <arguments>`, so the only difference from the
//! standalone binary is the repeated subcommand name — which [`Invocation`] strips — and the usage
//! text, which has to name the invocation a reader will actually type.

use std::process::ExitCode;

use progeny_cli::Invocation;

// musl's own allocator serializes every allocation and holds on to freed memory.
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    progeny_cli::main(Invocation::CargoSubcommand, std::env::args())
}
