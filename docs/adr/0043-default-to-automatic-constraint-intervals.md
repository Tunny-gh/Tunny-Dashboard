# ADR-0043: Default to automatic constraint intervals

Status: Accepted
Date: 2026-12-05

## Context

Broken Constraints summarizes trial feasibility by Study trial-number interval.
The end of a Journal or RDB read marks the end of data acquisition. The same
Study can receive more trials after that read or after a Tunny-managed run ends.
Different defaults based on run status could show different intervals when a
user reopens the same Study.

## Decision

Show trial-number intervals as the sole view in Broken Constraints. Default to
automatic division for every Study. Offer fixed-width intervals as a manual
option. Fixed width starts at 20 trial numbers per interval, anchored at trial
number 0. With a fixed width, each trial keeps its interval as records arrive.
Keep the selected mode across updates to the same Study, including the end of
an optimization run.

In automatic mode, recalculate the boundaries and aggregates from the current
Study records after each data update. Let `N` be the number of COMPLETE trials,
`a` the first recorded trial number, and `S` the inclusive span from the first
to the last recorded trial number across all states. For `N > 0`, use
`K = min(10, max(1, floor(N / 10)), S)` intervals whose boundaries are
`a + floor(j * S / K)` for `j = 0` through `K`, with each upper boundary
exclusive. Show the empty state when `N = 0`.

Use all COMPLETE trials in an interval as its denominator, including trials
with unverified feasibility. This denominator applies to both all-constraint
and individual-constraint scopes. Use the full active Study as described in
[ADR-0033](0033-apply-group-selection-to-chart-inputs.md).

## Alternatives

- Default to automatic division for a Study whose run Tunny observed finishing.
  This would tie the initial view to the execution context and could change the
  initial boundaries when the same Study was opened later from storage.
- Default to fixed width for all Studies. Automatic division sizes the view to
  the available trial history when the widget opens.
- Keep the automatic boundaries from the moment the user selected the mode.
  Recomputing lets the automatic view continue to cover the full Study as new
  trial numbers arrive.
- Exclude unverified trials from interval denominators. Including them shows
  how much evidence each interval contains while keeping each bar at 100%.
- Add a separate per-constraint summary. The interval view covers both a single
  constraint and all constraints with the same denominator.

## Consequences

New fixed-width intervals use the same trial-number boundaries for local and
imported Studies. Automatic boundaries can move earlier trials between bars
when the number of COMPLETE trials or the recorded trial-number span changes.
