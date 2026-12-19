# ADR-0047: Select representative trials around fixed pins

Status: Accepted
Date: 2026-12-18

## Context

[Issue #345](https://github.com/Tunny-gh/Tunny-Dashboard/issues/345) asks
for diverse designs to inspect together. Several highly ranked designs can
be nearly identical. A designer may already have bookmarked some designs
outside the region now under consideration.

## Decision

Offer MaxMin, DPP, Facility Location, ProtoDash and k-Medoids in
Representative Selection. Automatically choose only feasible completed
trials from the Study's Pareto front, all trials or the active selection.
Apply [ADR-0044](0044-use-optuna-per-trial-feasibility.md) in all three cases.
Keep an active empty selection distinct from a cleared filter.

Treat Study pins as fixed representatives even outside that population.
Count only additional, distinct trials toward the requested number. For
example, two pins and ten additions give twelve representatives. Include
pins in the distance calculation. Never modify the bookmarks.

Compare objectives, parameters or both. Give each axis equal weight within
its space and let users balance the two spaces independently of column
counts. Scale numeric differences by the observed range. Compare categories
by identity. Two missing observations match, and exactly one missing
observation gives the maximum difference.

Use a weighted mean of absolute axis differences as distance. Normalize
over the candidates and pins together. Diversity is the smallest pairwise
distance in the result. Coverage is one minus the mean distance from each
eligible candidate to the nearest representative. A pin outside the
population can cover a candidate without adding an observation to the mean.

Use deterministic selection so designers can repeat a comparison. MaxMin
uses farthest-first traversal. Facility Location greedily improves coverage.
k-Medoids starts from MaxMin and updates only the unpinned centers. DPP uses
[greedy MAP inference](https://arxiv.org/abs/1709.05135) with a small
diagonal regularizer to admit identical pinned designs.
[ProtoDash](https://arxiv.org/abs/1707.01212) selects by gradient and fits
nonnegative weights for the current set before each addition. Both kernel
methods use `exp(-4 * distance)`.

Preview the representatives, their separation and coverage before changing
any filters. Apply replaces all filters in the active scope with one filter
containing the representatives. Undo restores the previous filters and
their marks in one step. Respect [filter sharing](0040-decouple-canvas-group-layout-from-filter-sharing.md).

Group these tools under **Selection & Comparison**. Selecting diverse
designs, ranking designs by preference and comparing specific designs
serve different purposes. Use the same selection methods in separate 2D and
3D widgets. The display axes do not restrict the distance calculation. Reuse
the Pareto plots to show new representatives as teal diamonds and pins as
outlined squares. Default to the Pareto front for multi-objective Studies.
The 3D widget requires three objectives. For a single objective, use 2D,
default to all trials and plot the objective against the Study trial number.

Use a single Trial Table for the group's current selection. Preserve Study
order and use the same rows for CSV. With no filter, show every row. With
an empty selection, show none. A bookmark does not override a filter.
Apply includes the pins explicitly. This revises the Trial Table exception
in [ADR-0033](0033-apply-group-selection-to-chart-inputs.md).

Remove the separate MCDM Ranking widget and table modes. Show MCDM ranks
and cluster assignments in the corresponding scatter plot details. Two
plots in one group can use different weights or cluster settings, so a
trial ID alone cannot identify the result to put in a shared table.

## Alternatives

Counting pins against the request would make the number of new designs
depend on unrelated bookmarks. Restricting pins to the candidate set would
lose reference designs when a user narrows the search. Intersecting on
Apply as for [plot brushes](0039-refine-trial-selection-across-plots.md)
could immediately hide some of the chosen designs.

## Consequences

A result can include pinned violations and trials outside the active
filters. Distinguish those bookmarks from automatic choices. Applying a
result can widen the selection. Subsequent plot brushes refine it normally.
Differences in parameter presence can separate designs with different
conditional search spaces.
