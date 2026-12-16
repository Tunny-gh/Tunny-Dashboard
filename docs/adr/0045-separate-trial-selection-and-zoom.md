# ADR-0045: Separate trial selection and zoom in 2D plots

Status: Accepted
Date: 2026-12-17

## Context

[ADR-0038](0038-use-primary-drag-for-trial-selection-in-2d-plots.md)
assigned left drag to trial selection and removed rectangular zoom. Users
need to zoom directly into a region and clear a selection while staying
at the same zoom level.

## Decision

In 2D plots with trial selection, keep left drag for Rectangle or Lasso.
Each plot starts with Rectangle and provides both tools in its Selection
menu. A left double-click clears the plot's contribution to the selection
under [ADR-0039](0039-refine-trial-selection-across-plots.md).
Middle drag zooms to a rectangle. Middle double-click fits the data.
Wheel zoom and right-drag pan remain available.

## Alternatives

- Keeping double-click for zoom reset would require a separate gesture or
  a menu visit to clear the current filter.
- Opening Trial Details immediately on a point click would let the dialog
  intercept the second click, making filter clearing depend on point density.

## Consequences

Users can revise filters without losing their view, and zoom without
changing filters. Opening Trial Details on a point waits for egui's
double-click interval. Direct rectangle zoom requires a middle button.
