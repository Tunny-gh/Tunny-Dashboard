# ADR-0029: Share CI dependency caches through main

Status: Proposed
Date: 2026-11-30

## Context

A Windows run on `main` compiled for 28m 32s and ran tests for roughly two
minutes after a [Cargo cache miss](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/45957645878/job/140367745035).
An earlier [exact cache hit](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/41629185358/job/125894089275)
compiled for 10m 54s. When stable Rust moved from 1.100.0 to 1.100.1, the
existing `main` cache had a different compiler key. The [new Windows cache](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/46146023708/job/140982167145)
was scoped to the PR that created it. The repository held about 9.9 GB of
active cache entries during the investigation.

## Decision

Save Cargo dependency caches from `main`. Pull requests restore the caches
available to them through GitHub Actions. Keep the existing Rust Cache keys so
that compatible entries already saved on `main` can be reused.

Run the full workspace test suite on Windows and keep formatting, Clippy,
and the dependency audit on Linux. The macOS build runs in the release
workflow. Publish Cargo compilation timings from the Windows CI job to help
measure the remaining work after a cache hit.

## Alternatives

- Save Cargo caches on every PR. A PR that introduces dependencies could reuse
  its own cache on a rerun, at the cost of keeping large entries scoped to a
  single PR.
- Pin a Rust patch version in CI. This lets maintainers schedule compiler
  cache turnover and adds an explicit upgrade step for compiler fixes.

## Consequences

Several PRs can benefit from the same `main` cache. A compiler upgrade still
requires a cold build of the dependencies with the new compiler, and a PR can
rebuild its new dependencies on each run until they reach `main`. Removing
the macOS test job saves a runner and moves macOS build verification to the
release workflow.
