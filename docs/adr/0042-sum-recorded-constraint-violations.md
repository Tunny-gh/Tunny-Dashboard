# ADR-0042: Sum recorded constraint violations

Status: Accepted
Date: 2026-12-04

## Context

Recorded constraint values carry no unit metadata. Optuna's
[NSGA-II](https://github.com/optuna/optuna/blob/v5.1.0/optuna/samplers/nsgaii/_constraints_evaluation.py#L51-L65)
and [TPE](https://github.com/optuna/optuna/blob/v5.1.0/optuna/samplers/_tpe/sampler.py#L783-L790)
use the sum of positive recorded values as an infeasibility score. Constraint
History should support inspecting that raw total and comparing violations
relative to per-constraint scales. Users can enable normalization before they
know the units or a suitable reference magnitude.

## Decision

With normalization off, show the recorded signed value in the individual
constraint view and `sum(max(0, c_i))` in the total violation view. Use recorded
values directly even if the units are unknown. Identify the raw total as such
and leave its unit unspecified.

With normalization on, divide each value by its constraint's positive, finite
scale before applying the same calculation. In both modes, show a total only
for a complete, finite evaluation of the Study constraint set, as established
in [ADR-0041](0041-read-positional-and-named-constraints.md).

For each constraint, derive the automatic scale from the median magnitude of
its finite, nonzero COMPLETE values. Use `1` when there are no such values.
Recompute from the current Study records after data updates. A positive, finite
manual scale takes precedence for its constraint until the user returns it to
Automatic.

Share normalization scales across Constraint History instances for the same
Study. Save manual overrides in the session file under the data source, Study,
and Constraint ID. Restore them only for the matching data source and Study.

## Alternatives

- Require a declared common unit or scale before displaying the raw total.
  This would prevent inspection of the raw score for imported Studies whose
  constraint units are unavailable.
- Require normalization for every total. This would make inspection depend on
  configuring a scale for every constraint and hide the recorded-value total.
- Keep scales only in the running session. Persisting them with the session
  lets users reopen the same Study and reproduce its normalized display.
- Require users to set every scale manually. Automatic scales give users a
  usable normalized view before an engineering reference is available.
- Use the largest recorded magnitude. The median reduces the effect of an
  isolated extreme evaluation on the plotted scale.

## Consequences

Larger recorded values contribute more to the raw total. A Study data update
can change the scale and previously plotted normalized points. A manual scale
gives a fixed reference when that is important. Feasibility classification and
violation counts use the recorded signed values.
