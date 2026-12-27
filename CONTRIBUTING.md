# Contributing to Tunny Dashboard

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (stable 1.97.1 or later — the `libsqlite3-sys` dependency requires Rust stable 1.97.1+, so run `rustup update` if your toolchain is older)

Install Rust if not already present:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### LightGBM Library Setup

The sensitivity analysis features (SHAP, MDI, RF-ANOVA) and 2D PDP use LightGBM via a pre-built native library. These binaries are **not included in the repository** and must be placed manually before building.

#### Required files

| File | Platform | Description |
|---|---|---|
| `libs/lib_lightgbm.dll` | Windows | Shared library |
| `libs/lib_lightgbm.lib` | Windows | Import library for the linker |
| `libs/lib_lightgbm.dylib` | macOS | Shared library |

Place the files directly under the `libs/` directory at the project root:

```
Tunny-Dashboard/
└── libs/
    ├── lib_lightgbm.dll   (Windows)
    ├── lib_lightgbm.lib   (Windows)
    └── lib_lightgbm.dylib (macOS)
```

#### Where to download

Download the pre-built binaries from the [LightGBM GitHub Releases](https://github.com/microsoft/LightGBM/releases):

**Windows**

1. From the release assets, download `lib_lightgbm.zip`
2. Extract and copy `lib_lightgbm.dll` and `lib_lightgbm.lib` into `libs/`

**macOS**

The recommended way is to install via Homebrew, which provides the correct arm64 binary:

```bash
brew install lightgbm
cp $(brew --prefix lightgbm)/lib/lib_lightgbm.dylib libs/
# Bundle libomp (a LightGBM runtime dependency) alongside it so libs/ is
# self-contained and does not depend on Homebrew staying installed.
cp $(brew --prefix libomp)/lib/libomp.dylib libs/
chmod u+w libs/lib_lightgbm.dylib libs/libomp.dylib
```

After copying, fix the install name so the dynamic linker can find the library relative to the binary (this step is required once per copy):

```bash
install_name_tool -id "@rpath/lib_lightgbm.dylib" libs/lib_lightgbm.dylib
# Point the libomp dependency at the sibling copy via @loader_path.
install_name_tool -change \
  "@rpath/libomp.dylib" \
  "@loader_path/libomp.dylib" \
  libs/lib_lightgbm.dylib

# install_name_tool invalidates the code signature; re-sign ad-hoc so macOS
# will load the dylibs (otherwise binaries linking them are killed with SIGKILL).
# The Homebrew bottles are already signed, so --force is needed to re-sign.
codesign --force -s - libs/libomp.dylib
codesign --force -s - libs/lib_lightgbm.dylib
```

Alternatively, download from [LightGBM GitHub Releases](https://github.com/microsoft/LightGBM/releases) — make sure to pick the **arm64** asset (e.g. `LightGBM-*-macos-arm64.tar.gz`) and apply the same commands above.

> **Why are these commands needed?**
> The Homebrew-installed dylib embeds its Homebrew install path as its install name; the build system looks for the library via `@rpath`, so the name must be rewritten once after copying into `libs/`. Rewriting the binary invalidates its code signature, and macOS refuses to load (and SIGKILLs) a process that links an improperly signed dylib — `codesign -s -` re-signs it ad-hoc to fix this.

> The `lib_lightgbm.def` and `lib_lightgbm.exp` files sometimes bundled in LightGBM releases are not required.

## Building from Source

### Development Build

```bash
cargo run -p tunny-dashboard
```

Builds and runs the desktop application in debug mode.

### Release Build

```bash
cargo build --workspace --release
```

Builds an optimized release binary. The executable will be at:

- Windows: `target/release/TunnyDashboard.exe`
- macOS (Apple Silicon): `target/release/TunnyDashboard`

Windows x64 and macOS arm64 are the supported desktop targets. Linux is
used for CI tooling. Native AccessKit integration is enabled only on the
supported targets.

### Build Specific Workspace Members

```bash
# Build only the Study model and explicit management
cargo build -p tdashboard-study

# Build only storage/format I/O (no numerical native-library dependency)
cargo build -p tdashboard-io

# Build only explicit-input numerical analysis (requires LightGBM)
cargo build -p tdashboard-analysis

# Build real-evaluation loops and external integrations (requires LightGBM)
cargo build -p tdashboard-optimization-runner

# Build only the desktop app
cargo build -p tunny-dashboard

# Build only the MCP server
cargo build -p tdashboard-mcp
```

### Runtime (Windows)

On Windows, `lib_lightgbm.dll` must be discoverable at runtime. `crates/analysis/build.rs` automatically copies it into the Cargo target directory during build, so `cargo test` and `cargo run` work out of the box. For a standalone binary, place `lib_lightgbm.dll` alongside the executable.

`tdashboard-analysis` owns numerical dependencies and native-library linking.
The `libs/` directory remains at the workspace root, not inside the new crate.
GUI/MCP and optimization-runner targets retain their final-binary link/rpath
handling; an rlib's link arguments do not supply every executable's runtime path.
The exact workspace checks below include the analysis crate and its native tests.

The entry packages are `tunny-dashboard` and `tdashboard-mcp`; their executable
names remain `TunnyDashboard` and `tunny-mcp`. The workspace contains these two
entries and the four responsibility libraries listed above. Cross-boundary
ingestion/projection fixtures live in `crates/desktop/tests/`, above I/O and analysis;
neither library depends on the other, including for tests.

All six manifests live directly under `crates/`: `desktop/`, `mcp/`, `study/`,
`io/`, `analysis/`, and `optimization-runner/`. The desktop package exposes the
Rust library `tunny_dashboard`; package selectors and executable names are unchanged.

## Development Commands

The [Rust workflow](.github/workflows/ci.yml) runs on pull requests to
`main` and pushes to `main`. It skips changes limited to root Markdown files,
`docs/`, the PR template, Dependabot configuration, or the audit workflow.
The [security audit](.github/workflows/audit.yml) runs on PRs and pushes
to `main`, including audit tool updates.

Eligible PRs always run Clippy and the Windows workspace tests. Merging
cancels any unfinished Rust and audit runs for that PR. On the separate
push to `main`, an exact Cargo cache hit on Linux skips Clippy and an exact
hit on Windows skips the build and tests. Each platform still runs its
checks on a partial hit or miss. Formatting and the audit are independent
of cache hits. Wait for PR checks before merging to verify source changes.

Commands marked **CI** use the exact flags shown below. Unmarked commands
are local conveniences.

### Run Tests

**CI** runs the `build-test` job on Windows with the `ci-test` profile.

```bash
cargo test --workspace --locked --profile ci-test --timings
```

The `cargo-timings-windows` artifact shows the time spent compiling each build
unit. Pull requests can restore Cargo caches saved by CI runs on `main`.
The `ci-test` profile omits debug symbols and incremental build data. It keeps
numerical code optimized and compiles the desktop crate at optimization level
0. Use the default development profile for local debugging.

Local only (quicker feedback, uses the default dev profile):

```bash
cargo test -p tdashboard-study
cargo test -p tdashboard-io
cargo test -p tdashboard-analysis
cargo test -p tunny-dashboard
```

Run tests with output:

```bash
cargo test -- --nocapture
```

### Formatting

Always run these before committing. **CI** (see the `lint` job):

```bash
cargo fmt --all -- --check
```

Local only:

```bash
cargo fmt -p tdashboard-mcp -- --check
```

To apply formatting instead of just checking it, drop `-- --check` from any of the above.

### Static Analysis

Always run this before committing. **CI** (see the `lint` job; runs on Linux, `--all-targets` is required so that test code is also covered by clippy):

```bash
cargo clippy --workspace --all-targets --locked -- -D warnings
```

### Security Audit

**CI** (see the `audit` job; requires `cargo-audit` to be installed locally):

```bash
pwsh -NoProfile -File .github/scripts/audit.ps1
```

The audit checks each release target and the Linux/BSD dependency trees
separately. It fails if any of them includes `zbus`. Cargo records the Unix
adapter of `accesskit_winit` in the cross-platform lockfile even when no
individual build selects it. Plain `cargo audit` therefore still reports
[RUSTSEC-2026-0724](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0724.md).
The script excludes only that advisory after checking the trees. Remove
the exception when the locked adapter uses a patched `zbus` or drops it.

### Run the Application

```bash
cargo run -p tunny-dashboard
```

### Benchmark

```bash
cargo bench -p tdashboard-analysis
cargo bench -p tunny-dashboard --bench journal_bench
```

### GUI Verification

The startup beta notice blocks the window on a machine that has not dismissed it
yet (including clean environments and CI). Pass the undocumented
`--no-beta-notice` flag when driving the app for screenshots or automated checks:

```bash
cargo run -p tunny-dashboard -- --no-beta-notice -i path/to/study.db
```

Artifact Animation also has an opt-in native wgpu screenshot/GIF check. It opens
a test window and validates frame order, dimensions, timing, and content-only
cropping through the production capture path. Run it on an interactive desktop
(PowerShell example):

```powershell
$env:TUNNY_NATIVE_CAPTURE_CHECK = "1"
cargo test -p tunny-dashboard --locked --profile ci-test --test artifact_animation_native
Remove-Item Env:\TUNNY_NATIVE_CAPTURE_CHECK
```

Optional `TUNNY_NATIVE_CAPTURE_FRAMES` (default 3) and
`TUNNY_NATIVE_CAPTURE_SCALE` (default 1) exercise longer sequences and canvas
scaling. `TUNNY_NATIVE_CAPTURE_OUTPUT` keeps the generated GIF at a chosen path;
otherwise the test uses a temporary directory. The workspace test command
excludes this interactive harness. Select it explicitly with `--test
artifact_animation_native` as shown above. Without the opt-in variable the
explicit command builds the harness and skips the native check.

`TUNNY_NATIVE_CAPTURE_SKIP` (default 0) checks shared preview/GIF sampling,
including an appended final frame. The harness first plays the selected live
sequence, then verifies matching GIF order, full prefix observations, and the
exact 330 ms default GIF delay.
The same harness supports an opt-in Animation workload probe; see the
[performance evaluation](docs/reports/2026-10-09_artifact-animation-followup-performance.md)
for synthetic reproduction and the distinction between headless readiness and
native playback measurements.

Native workload measurements use event-driven repaint scheduling by default:
only widget deadlines, worker completions, and normal framework events drive
playback after the initial Play handoff. `TUNNY_ANIMATION_PERF_CONTINUOUS=1`
explicitly enables the older continuous-redraw diagnostic; its timing does not
verify idle deadline-driven preparation.

## Documentation

`docs/` is organized by purpose, not by feature:

| Folder | Purpose |
| --- | --- |
| `docs/guides/` | User-facing how-to guides (process integration, Grasshopper/Tunny integration) |
| `docs/planning/` | Forward-looking strategy (`roadmap.md`) |
| `docs/reports/` | Dated, one-off audits and investigations (quality reviews, cross-validation, gap analyses) — filename or subfolder prefixed `YYYY-MM-DD_` |
| `docs/adr/` | Durable architectural and design decisions, with the context and rejected alternatives behind them — entry point and index at [`docs/adr/README.md`](docs/adr/README.md) |

Two things must be updated alongside the code change itself, not deferred to a
later cleanup pass:

### CHANGELOG.md

A user-facing change (new feature, behavior change, bug fix) adds an entry
under `[Unreleased]` in [`CHANGELOG.md`](CHANGELOG.md), in the same commit as
the change. Internal refactors, test-only changes, and doc-only changes don't
need an entry — the changelog is for people deciding whether to upgrade, not
a commit log.

### docs/adr/

A durable design decision gets an ADR under `docs/adr/`, in the same commit as
the change. A decision needs an ADR when at least one of these holds: it is
costly to reverse later; it would be surprising without historical context; or a
real alternative existed and a trade-off was made. Routine fixes, small
refactors, dependency updates, UI or documentation tweaks, and ordinary tests do
not get ADRs. [`docs/adr/README.md`](docs/adr/README.md) defines the file naming,
sections, and status vocabulary.

## Releasing

Releases are built by [`.github/workflows/release.yml`](.github/workflows/release.yml),
which publishes when a `v*` tag is pushed. Pull requests do not run this workflow.
`workflow_dispatch` supports building and uploading Windows/macOS packages on
demand; runs on non-tag refs do not publish a GitHub Release.

1. Move the [`CHANGELOG.md`](CHANGELOG.md) `[Unreleased]` entries under a new
   `[<version>]` heading and add a fresh empty `[Unreleased]` section above it.
2. Bump `version` in `crates/desktop/Cargo.toml` and commit the updated `Cargo.lock`
   together with the changelog update.
3. Tag the commit as `v<version>` — the tag must match the crate version exactly.
4. Push the tag.

Step 2's version bump is not optional. The startup beta notice records the
version the user dismissed it for (`CARGO_PKG_VERSION`), so a release that
reuses the previous version number would never show the notice again to
existing users. The release workflow verifies the tag against
`crates/desktop/Cargo.toml` and fails on a mismatch.
