# ADR-0033: Apply group selection to chart inputs

Status: Accepted
Date: 2026-12-01

## Context

Canvas groups share trial IDs. A selection can emphasize individual marks,
restrict the rows in a table, or change the observations behind a statistic.
The resulting displays need to preserve trial identity and explain which
values are computed from a subset.

## Decision

Keep the original coordinates and dim unselected marks in Optimization
History, Timeline, Intermediate Values, and the linked scatter plots. In
Optimization History, compute Best Value and Moving Average from the selected
base Study trials and use their Study-local trial numbers. Pause comparison
series in Optimization History and EDF during selection. Pareto comparison
continues to show each Study's full front.

Filter table rows, gallery cards, ranking entries, and Animation frames before
applying display limits, pagination, or frame skip. PDP observed overlays
include pinned trials. [ADR-0047](0047-select-representative-trials.md)
removes the earlier pin exception for Trial Table rows and CSV. Animation prefix analysis uses the full Study
history at the selected frame's trial number, as in ADR-0018.

Use the selected observations for distribution and correlation statistics,
Scatter Matrix, EDF, and Observed Contour. Keep fitted models, projections,
cluster assignments, and scores on the full Study. Use separate selection
states for a cleared selection and an active selection with zero matches.

Constraint History keeps points at their original trial numbers and values.
Dim points outside the active trial selection using the same presentation as
Optimization History. Broken Constraints aggregates the full active Study.
Its populations and interval boundaries stay fixed across changes
to trial selection, pinning, and zoom.

Keep each constraint widget's display controls local. Open Constraint History
from the widget picker and choose the displayed constraint within that widget.
Use the existing trial selection as the only interaction shared by the
constraint widgets.

## Alternatives

Apply one filtered Study input to every widget. This would remove the context
shown in trial timelines and change fitted models, ranks, and cluster
assignments while brushing.

Recalculate Broken Constraints from selected trials. Using the full Study
gives users a stable reference for counts and rates while they explore a
selected subset in Constraint History.

Open or retarget Constraint History from Broken Constraints. Keeping constraint
controls local lets users maintain independent displays on the same canvas.

## Consequences

Presentation caches and contour requests distinguish selections from the same
Study revision. Widgets and their CSV exports use the same selection where
they present a subset. Different groups can show different subsets of a Study
without changing its underlying analysis.
