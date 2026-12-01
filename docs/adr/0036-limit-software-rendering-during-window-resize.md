# ADR-0036: Limit software rendering during window resize

Status: Accepted
Date: 2026-12-01

## Context

[ADR-0035](0035-sample-parallel-coordinates-during-canvas-motion.md)
reduced CPU work during canvas interactions. On Windows with a software
adapter, resizing the window also waits for the preceding frame to
finish before wgpu can reconfigure the surface. Trial markers and
translucent polylines still take substantial time to rasterize on a
software adapter.

## Decision

During live window resizing on a software graphics adapter, bound the
number of visible trial markers drawn per dense series in Optimization
History and Pareto Scatter 2D. Retain the original plot bounds, hover and
selection data, summary lines, and distinct Pareto front and highlight
markers. Use a lower Parallel Coordinates line limit for the same resize
preview. Restore normal detail when the viewport settles. Chart captures
render normal detail.

## Alternatives

- Change the window presentation mode. That can reduce synchronization
  overhead without reducing the time needed to rasterize a submitted frame.
- Retain full-resolution chart textures. That would require invalidation
  for changes to plot bounds, scale, Study revisions, and selections.

## Consequences

The resize preview limits rendering work while retaining chart context.
Hardware adapters continue to use the existing canvas preview limits.
The resize preview and its timers remain presentation state.
