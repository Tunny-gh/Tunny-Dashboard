# ADR-0035: Sample Parallel Coordinates during canvas motion

Status: Accepted
Date: 2026-12-01

## Context

Dense Parallel Coordinates charts cover many of the same pixels with
translucent lines. The cost of blending these lines can dominate native
frames while the canvas is moving or the Windows viewport is resizing.

## Decision

Use a smaller, evenly spaced rendering sample during canvas movement,
marquee selection, and live viewport resizing. Restore normal detail once
the pointer gesture ends or the viewport size settles. Keep the axis ranges
and selections based on the same Study data. Chart captures render normal
detail.

## Alternatives

- Apply a smaller permanent cap. That lowers the cost of static frames and
  can also hide detail when the user is inspecting a chart.
- Cache the rendered chart as a texture. That requires tracking size,
  scale, selected trials and chart settings to know when to redraw it.

## Consequences

The chart stays visible during layout interactions with a temporary
reduction in line density. The Study, selection, and export data retain
their original values.
