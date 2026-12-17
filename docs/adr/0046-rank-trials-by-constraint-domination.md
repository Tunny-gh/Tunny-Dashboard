# ADR-0046: Rank trials by constraint domination

Status: Accepted
Date: 2026-12-17

## Context

Rank Plot previously gave the best color to an optimal objective even when
that trial violated a constraint. A marker can reveal the violation, but
the color and CSV percentile would still recommend it over feasible trials.

## Decision

Apply the feasibility rules in [ADR-0044](0044-use-optuna-per-trial-feasibility.md).
Order feasible trials by the selected objective and its direction, then
infeasible trials by the sum of their positive recorded constraint values.
Equal sums share the average rank regardless of the objective. Use the same
population for both dimensions and CSV export, before sampling and filtering
by displayed coordinates. Exclude unverified trials from the denominator
and assign them percentile 1 as for non-finite objectives.

## Alternatives

Ordering every point by the objective alone can make infeasible designs
appear preferable. Summing signed values lets slack cancel violations.
Using the optional normalization in Constraint History would make a view
setting change ranks in unrelated charts and exports.

## Consequences

The raw units of each constraint influence the ordering of violations.
If every ranked trial violates a constraint, the best color can identify
the least violation. Marker shapes keep feasibility visible at every rank.
