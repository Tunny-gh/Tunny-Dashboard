# ADR-0039: Refine trial selection across plots

Status: Accepted
Date: 2026-12-01

## Context

Canvas groups let users inspect the same trials from several perspectives.
For example, Parallel Coordinates can narrow trials by parameter values, and
Optimization History can narrow the result by objective value and trial number.

## Decision

[ADR-0047](0047-select-representative-trials.md) defines an explicit
replacement action for Representative Selection.

Each contributing widget supplies one current trial filter. A new region
in a 2D plot replaces that widget's previous filter. The shared trial
selection is the intersection of the current filters from the group's
widgets. With no active filters, the scope includes all trials.

Each contributing widget offers Clear This Filter. It removes that widget's
filter from the intersection and is undoable in the group's selection history
when filter sharing is enabled.

## Alternatives

- Let each new selection replace the current set, as Pareto Scatter 2D did
  with its original rectangle tool. This makes it easy to start a new
  selection and discards the refinement already made in other widgets.
- Intersect every new region with the previous result. This accumulates
  constraints from repeated drags in the same plot and makes users undo or
  clear a filter before they can widen that plot's region.

## Consequences

Users can narrow the same group of trials from multiple plots and revise an
individual plot's contribution by drawing a new region there. An intersection
with no common trials produces an active selection with zero matches, as
defined in [ADR-0033](0033-apply-group-selection-to-chart-inputs.md).
