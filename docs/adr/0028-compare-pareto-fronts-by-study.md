# ADR-0028: Compare Pareto fronts by study

Status: Accepted
Date: 2026-11-27

## Context

Pareto scatter plots use color to show trial status in one Study. With several
Studies on the same axes, readers need to identify the Study behind each point.
The plotted axes can also omit objectives that affect front membership.

## Decision

Overlay each compatible Study's finalized front in Pareto Scatter 2D and 3D.
The Compare selector requires the full set of objective names and their
directions to agree. Resolve axes by name so a different objective order is
supported. Each front uses the Study's own Pareto ranks and feasibility policy
over all of its objectives.

Use green for the current Study, following Convergence Indicators. Reuse the
Compare colors for the other Studies and identify them by name in the legend.
The comparison shows observed front points only. In 3D, all visible fronts share
the same axis bounds, calculated from their combined values.

## Alternatives

- Coloring every trial by both Study and status would retain more information,
  but dense dominated trials would obscure the fronts and make the legend grow
  with both Studies and statuses.
- Computing a front from the union would answer which trials are non-dominated
  overall, but a stronger Study could hide another Study's entire front.
- Matching the plotted axes alone would allow fronts based on different
  objective spaces to appear directly comparable.

## Consequences

Readers can compare the trade-offs each Study found, even if one Study dominates
another overall. Trial status and surrogate predictions remain available in the
single-Study view. Selection and trial details are scoped to the current Study.
The six comparison colors repeat when more than six comparison Studies are loaded.
