//! The standalone binary.

use std::process::ExitCode;

use progeny_cli::Invocation;

// musl's own allocator serializes every allocation and holds on to freed memory.
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    progeny_cli::main(Invocation::Standalone, std::env::args())
}
