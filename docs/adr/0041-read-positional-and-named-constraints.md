# ADR-0041: Read positional and named constraints

Status: Superseded by ADR-0044
Date: 2026-12-04

## Context

Tunny reads the constraint arrays recorded by Optuna's `constraints_func` and
Tunny's optimization runners. [Optuna 5](https://github.com/optuna/optuna/releases/tag/v5.0.0)
introduced `Trial.set_constraint`, which records each constraint under its own
name. The name identifies the same constraint across trials regardless of the
order in which the values were recorded. Optuna's feasibility check considers
the values recorded on each trial. Tunny's feasibility check also asks whether
all expected values were observed. The named constraint API records values per
trial, so the observed names are the available evidence for the Study's set.
The [Optuna 5 reader](https://github.com/optuna/optuna/blob/v5.1.0/optuna/study/_constrained_optimization.py#L35-L51)
uses zero-based index strings for array entries and gives named entries
precedence when they have the same key.

## Decision

Read positional and named constraints from Journal and RDB sources. Use each
array entry's zero-based position as a decimal string and use each named
entry's exact recorded name as its ID. Treat the two entries as one constraint
when their IDs match exactly. Within a trial, use the named entry when both
formats supply the same ID. Names such as `01` and `stress` retain their own IDs.

Use the union of constraint names in the Study's current trial records across
all states as its expected named constraint set. A recorded name contributes to
the set even when its value is missing or nonfinite. Recompute earlier trial
classifications and affected chart results when a newly observed name expands
the set, including when it is observed only on a trial outside the chart's
COMPLETE population.

Apply the three states from
[ADR-0007](0007-distinguish-three-constraint-feasibility-states.md) to both
formats. A finite positive value establishes **Infeasible**. A complete finite
evaluation with every expected value at or below zero establishes **Feasible**.
The remaining evaluations are **Feasibility unverified**. The total violation
history requires a complete finite evaluation, including for trials with a
confirmed violation.

Share the resolved constraint observations and Study constraint set with both
the new constraint widgets and existing analyses, including Pareto views and
reports. Preserve the existing feasibility and ranking rules, optimization
behavior, and Journal writing format.

Use recorded constraint evidence as the Study prerequisite for Constraint
History and Broken Constraints. For a Study without that evidence, disable
their picker tiles and show the requirement in existing placements using the
same availability pattern as Pareto Scatter 3D. For a constrained Study whose
constraint set is unavailable, show an empty state that explains the missing
data. If a set is known, count COMPLETE trials with missing evaluations as
**Feasibility unverified** when no finite recorded value establishes a
violation.

## Alternatives

- Limit v0.3 to the array format. This would leave out Studies that use Optuna
  5's named constraint API and omit the names from the per-constraint views.
- Treat a trial as feasible whenever its recorded values are nonpositive, as
  Optuna 5's feasibility check does. This would allow Study constraints with
  missing results to count as satisfied in the interval view.
- Require an explicit list of names to enable all-constraint views. Deriving
  the set from trial records makes these views usable without another setup
  step for Studies that apply the same constraints across trials.
- Use distinct IDs for the same key in each format. This would split one
  constraint's history and introduce missing evaluations when a Study changes
  formats while keeping the same key.
- Read named constraints only for the new widgets. This would let a trial
  appear infeasible in a constraint widget and still qualify for the feasible
  Pareto front because the Pareto view could see only positional observations.
- Offer both constraint widgets for every Study. Applying the existing widget
  prerequisite pattern explains availability in both the picker and placed
  widgets when the active Study changes.

## Consequences

The common Study read path carries constraint identity into analysis. Existing
Pareto and report results for imported Studies with named constraints can
change because they now use the recorded observations. The constraint widgets
can show recorded names and use each trial's signed values.

The named constraint set assumes a common set of constraints across a Study.
If a trial intentionally omits an observed name, its evaluation is incomplete
under this policy. A constraint whose name has never been recorded cannot yet
contribute to the set.
