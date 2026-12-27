# Architecture Decision Records

An Architecture Decision Record (ADR) captures a durable design decision and,
more importantly, the "why" behind it — the reasoning that code alone does not
show. An ADR states what was chosen, what alternatives were considered, why the
alternatives were rejected, and what the choice commits the project to.

This directory is the stable source of truth for those decisions. Implementation
logs, task status, and TODOs do not belong here; they live in Issues, and
user-facing changes live in [CHANGELOG.md](../../CHANGELOG.md).

## When an ADR is required

Write an ADR when **at least one** of these holds:

1. The decision is costly to reverse later.
2. The decision would be surprising without the historical context.
3. A real alternative existed and a trade-off was made.

Routine fixes, small refactors, dependency updates, UI or documentation
tweaks, and ordinary tests do **not** get ADRs.
`CONTRIBUTING.md#documentation` states the same rule for contributors.

## Format

- File name: `NNNN-kebab-title.md` — a 4-digit, zero-padded, sequential number
  plus a short kebab-case title. Numbers are never reused or renumbered.
- The body starts with the title as `# ADR-NNNN: Title`.
- Two meta lines follow, `Status:` and `Date:`, then the sections below, in
  order.

```
# ADR-NNNN: Title

Status: Accepted
Date: YYYY-MM-DD

## Context

## Decision

## Alternatives

## Consequences
```

- `Status` is one of:
  - `Accepted` — the default; the decision is in force.
  - `Proposed` — written down but not yet agreed.
  - `Superseded by ADR-NNNN` — a later ADR replaced it.
  - `Deprecated` — no longer in force, with no direct replacement.
- `Date` is the date the decision was accepted for an `Accepted` ADR, or the
  date it was proposed for a `Proposed` ADR (which has no acceptance date yet),
  in `YYYY-MM-DD`. If the decision predates the ADR that records it, keep this
  acceptance or proposal date here and note the original timing in `Context`.
- `Context` gives the background and the forces at play. `Decision` states the
  choice. `Alternatives` lists the options that were rejected and why.
  `Consequences` states what follows, including the downsides accepted.

## Discovery order

When you need to understand why the project is the way it is, read in this
order:

1. [`AGENTS.md`](../../AGENTS.md) — binding project conventions.
2. Relevant ADRs in this directory — durable design decisions.
3. Relevant [`docs/reports/`](../reports/) and [`docs/planning/`](../planning/)
   — dated investigations and forward-looking strategy.
4. The code itself.

## Index

| # | Title | Status | Date |
| --- | --- | --- | --- |
| 0001 | [Documentation architecture](0001-documentation-architecture.md) | Accepted | 2026-09-17 |
| 0002 | [Phase 2 scope — extend into the execution loop](0002-phase-2-scope.md) | Accepted | 2026-07-16 |
| 0003 | [Parse .ghx directly for Grasshopper integration](0003-ghx-direct-parsing.md) | Accepted | 2026-07-16 |
| 0004 | [Display mixed-type trial user attributes separately](0004-display-mixed-type-user-attributes-separately.md) | Superseded by ADR-0005 | 2026-09-29 |
| 0005 | [Present trial user attributes by key](0005-present-user-attributes-by-key.md) | Accepted | 2026-09-29 |
| 0006 | [Represent missing numeric parameters as NaN](0006-represent-missing-numeric-parameters-as-nan.md) | Accepted | 2026-09-30 |
| 0007 | [Distinguish three constraint feasibility states](0007-distinguish-three-constraint-feasibility-states.md) | Superseded by ADR-0044 | 2026-09-30 |
| 0008 | [Auto surrogate selection preference](0008-auto-surrogate-selection-preference.md) | Accepted | 2026-10-01 |
| 0009 | [Exclude nominal categorical parameters from Spearman and Ridge](0009-exclude-nominal-categorical-parameters-from-spearman-and-ridge.md) | Accepted | 2026-10-01 |
| 0010 | [Reject negative MCDM weights](0010-reject-negative-mcdm-weights.md) | Accepted | 2026-10-01 |
| 0011 | [Session artifact root default](0011-session-artifact-root-default.md) | Accepted | 2026-10-03 |
| 0012 | [Scope artifacts to storage](0012-scope-artifacts-to-storage.md) | Accepted | 2026-10-03 |
| 0013 | [Preserve parameter distributions for grouping](0013-preserve-parameter-distributions-for-grouping.md) | Accepted | 2026-10-04 |
| 0014 | [Preserve category identity and presence](0014-preserve-category-identity-and-presence.md) | Accepted | 2026-10-04 |
| 0015 | [Explicit Grasshopper optimization methods](0015-explicit-grasshopper-optimization-methods.md) | Accepted | 2026-10-07 |
| 0016 | [Artifact Animation export interaction](0016-artifact-animation-export-interaction.md) | Accepted | 2026-10-08 |
| 0017 | [Artifact Animation frame resource ownership](0017-artifact-animation-frame-resource-ownership.md) | Superseded by ADR-0018 | 2026-10-08 |
| 0018 | [Artifact Animation timing, export sampling, and cache policy](0018-artifact-animation-timing-export-and-cache-policy.md) | Accepted | 2026-10-09 |
| 0019 | [Responsibility refactoring goal and scope](0019-responsibility-refactoring-goal-and-scope.md) | Accepted | 2026-10-16 |
| 0020 | [Commit Study updates by validated batch](0020-commit-study-updates-by-validated-batch.md) | Accepted | 2026-10-16 |
| 0021 | [Study, analysis, and I/O boundary contracts](0021-study-analysis-and-io-boundary-contracts.md) | Accepted | 2026-10-16 |
| 0022 | [Retain recorded Journal attributes for postprocessing](0022-retain-recorded-journal-attributes-for-postprocessing.md) | Accepted | 2026-10-18 |
| 0023 | [Include supported attribute changes in RDB fingerprints](0023-include-supported-attribute-changes-in-rdb-fingerprints.md) | Accepted | 2026-10-18 |
| 0024 | [Require explicit opt-in to reuse Journal Studies](0024-require-explicit-opt-in-to-reuse-journal-studies.md) | Accepted | 2026-10-22 |
| 0025 | [Consolidate workspace crate placement](0025-consolidate-workspace-crate-placement.md) | Accepted | 2026-10-24 |
| 0026 | [Retain partial ALL-objective importance results](0026-retain-partial-all-objective-importance-results.md) | Accepted | 2026-10-25 |
| 0027 | [Index Journal records for Study selection](0027-index-journal-records-for-study-selection.md) | Accepted | 2026-11-27 |
| 0028 | [Compare Pareto fronts by study](0028-compare-pareto-fronts-by-study.md) | Accepted | 2026-11-27 |
| 0029 | [Share CI dependency caches through main](0029-share-ci-dependency-caches-through-main.md) | Proposed | 2026-11-30 |
| 0030 | [Place plot legends using rendered series](0030-place-plot-legends-using-rendered-series.md) | Accepted | 2026-11-30 |
| 0031 | [Store canvas groups as flat sets of widget IDs](0031-store-canvas-groups-as-flat-sets.md) | Accepted | 2026-11-30 |
| 0032 | [Scope trial selection to canvas groups](0032-scope-trial-selection-to-canvas-groups.md) | Accepted | 2026-11-30 |
| 0033 | [Apply group selection to chart inputs](0033-apply-group-selection-to-chart-inputs.md) | Accepted | 2026-12-01 |
| 0038 | [Use primary drag for trial selection in 2D plots](0038-use-primary-drag-for-trial-selection-in-2d-plots.md) | Superseded by ADR-0045 | 2026-12-01 |
| 0039 | [Refine trial selection across plots](0039-refine-trial-selection-across-plots.md) | Accepted | 2026-12-01 |
| 0040 | [Decouple canvas group layout from filter sharing](0040-decouple-canvas-group-layout-from-filter-sharing.md) | Accepted | 2026-12-01 |
| 0041 | [Read positional and named constraints](0041-read-positional-and-named-constraints.md) | Superseded by ADR-0044 | 2026-12-04 |
| 0042 | [Sum recorded constraint violations](0042-sum-recorded-constraint-violations.md) | Accepted | 2026-12-04 |
| 0043 | [Default to automatic constraint intervals](0043-default-to-automatic-constraint-intervals.md) | Accepted | 2026-12-05 |
| 0044 | [Use Optuna 5.1 per-trial feasibility](0044-use-optuna-per-trial-feasibility.md) | Accepted | 2026-12-13 |
| 0045 | [Separate trial selection and zoom in 2D plots](0045-separate-trial-selection-and-zoom.md) | Accepted | 2026-12-17 |
| 0046 | [Rank trials by constraint domination](0046-rank-trials-by-constraint-domination.md) | Accepted | 2026-12-17 |
| 0047 | [Select representative trials around fixed pins](0047-select-representative-trials.md) | Accepted | 2026-12-18 |
| 0048 | [Filter by the Study Pareto front](0048-filter-by-study-pareto-front.md) | Accepted | 2026-12-19 |
| 0049 | [Local artifact previews](0049-local-artifact-previews.md) | Accepted | 2026-12-19 |
| 0050 | [Reduce repeated desktop builds in CI](0050-reduce-repeated-desktop-builds-in-ci.md) | Proposed | 2026-12-27 |
| 0051 | [Keep zbus out of desktop builds](0051-keep-zbus-out-of-desktop-builds.md) | Proposed | 2026-12-27 |
