# ADR-0048: Filter by the Study Pareto front

Status: Accepted
Date: 2026-12-19

## Context

[Issue #338](https://github.com/Tunny-gh/Tunny-Dashboard/issues/338) asks for
consistent narrowing in Parallel Coordinates, Pareto plots and CSV. A trial
can become nondominated when a user brushes away its dominator.

## Decision

Use the intersection of the finalized feasible Study front across all
objectives and the current selection. Offer Pareto Only in Parallel Coordinates
and both Pareto plots. Apply the toggle to the current selection scope under
[ADR-0040](0040-decouple-canvas-group-layout-from-filter-sharing.md). Keep
brushes and regions independently editable. Chart CSV and the selected rows
in Trial Table use the same trial IDs. The toolbar's Pareto Only export
continues to provide the whole Study front.

## Alternatives

Recomputing a front over the selected subset would promote dominated designs
when the user hides a better design. Replacing a brush with the front loses
the original range when the toggle is cleared.

## Consequences

A filter can match zero trials. An empty filtered CSV contains only headers.
Reload must resolve the current front again, including for selection history.
Comparison studies keep their own fronts under [ADR-0028](0028-compare-pareto-fronts-by-study.md).
