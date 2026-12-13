# ADR-0044: Use Optuna 5.1 per-trial feasibility

Status: Accepted
Date: 2026-12-13

## Context

A study can contain legacy positional constraints, named constraints, or both.
A new name on a later or unfinished trial used to disqualify earlier trials
from the dashboard's best results. Optuna 5.1 still selected those trials.
The minimum reported by a single-objective report could also be a violation.

## Decision

Apply Optuna's `all(value <= 0 for value in trial.constraints.values())`
to the observations on each trial. Positional IDs are decimal strings.
A named value with exactly the same ID takes precedence. An empty mapping
passes. A positive value, including positive infinity, is a violation.
A recorded NaN without a known violation remains unverified and ineligible.

Keep the study-wide union of IDs for display. Missing cells stay missing.
A breakdown for one ID cannot verify that ID on a trial that lacks it.
Keep the separate objective-only comparison when no feasible Pareto front
exists. Never label such a comparison as a feasible result.

New evaluations write each configured name as an Optuna `constraints:<name>`
system attribute. Explicit resumption can append to a legacy journal without
rewriting its history. Reading and exporting do not migrate the source.
Keep the writer's existing checks for study identity and compatible directions.

## Alternatives

Requiring all observed IDs on every trial, as in ADR-0007 and ADR-0041,
provided a conservative completeness check but changed results retroactively.
Requiring a version stamp or converting existing files would prevent normal
resumption of studies created by Optuna itself.

## Consequences

A best result can lack a constraint introduced later. Inspect individual
constraint columns to assess coverage. Older readers that only recognize
arrays may miss new constraints. Use a copy when retaining compatibility
with those readers is important.
