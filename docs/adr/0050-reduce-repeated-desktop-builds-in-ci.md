# ADR-0050: Reduce repeated desktop builds in CI

Status: Proposed
Date: 2026-12-27

## Context

Both [the first run of #351](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/51949269398/job/160617276980)
and [the rerun after fixing Clippy](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/52094864921/job/161081983867)
missed the Cargo cache after the move to Rust 1.101.0. Each spent 25m 03s
compiling on Windows. Running 1,345 tests took under two minutes.
An [earlier PR with a matching cache](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/50488695301/job/155786350897)
still spent 8m 22s compiling workspace targets.

The [Cargo timings on main](https://github.com/Tunny-gh/Tunny-Dashboard/actions/runs/51530780745)
showed four expensive compilations of the desktop modules. The library took
212s, its unit tests 241s, the executable 218s and the interactive capture
harness 231s. These times overlap. The harness embeds the desktop modules
to exercise private code and exits without capturing anything on CI.

## Decision

Link the desktop executable against its existing library. Build the
interactive harness on explicit selection and keep it in all-target Clippy.
Keep the numerical crates optimized in `ci-test` and turn off optimization
for the desktop crate. Omit debug symbols and incremental state in this
profile because CI uses disposable runners and caches dependencies.

Run the dependency audit independently on every PR to main and every push
to main. Skip the Rust workflow for documentation and selected repository
metadata changes, including updates confined to the audit workflow. Keep
the [main cache policy](0029-share-ci-dependency-caches-through-main.md).
Run all checks on eligible PRs. On a push to main, skip Clippy on an
exact Linux Cargo cache hit and skip the Windows build and tests on an
exact Windows Cargo cache hit. Partial matches still rebuild. Formatting
and the audit do not depend on these caches.

Group each workflow's PR runs by PR number, including the close event
after a merge. This cancels unfinished PR work even though the merge
event uses the base ref. Keep main pushes and unmerged closes separate.
Close events start no jobs.

## Alternatives

Removing numerical tests saves little of the elapsed time and loses coverage.
Removing main builds entirely would stop refreshing shared caches after
dependency changes. Choosing jobs from the PR author or title could skip a build when
someone adds code to a dependency update.

## Consequences

Use the development profile for detailed debugging. Run the native capture
check explicitly on an interactive desktop to verify linking and rendering.
Changes to the audit action alone no longer compile the application.
Cargo cache keys can match across source changes. Merging early may leave
those changes untested when the main build is skipped.
Revisit the path exclusions if build inputs move into excluded locations or
branch rules start requiring the skipped workflow's checks.
