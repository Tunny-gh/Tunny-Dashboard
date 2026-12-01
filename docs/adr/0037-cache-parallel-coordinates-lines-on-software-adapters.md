# ADR-0037: Cache Parallel Coordinates lines on software adapters

Status: Accepted
Date: 2026-12-01

## Context

[ADR-0036](0036-limit-software-rendering-during-window-resize.md) limits what
the application submits during a resize. The first resize still waits for
work from the preceding steady frame. On Windows software rendering, dense
translucent Parallel Coordinates paths account for most of that delay.

## Decision

On a software graphics adapter, rasterize the steady canvas chart’s trial
lines into a bounded transparent texture on a worker and reuse it while
the data, line appearance, chart geometry, and pixel size match. Keep
the normal set of lines in the texture. Use sampled lines while a new
texture is pending or during the existing motion preview. Draw axes,
labels, and brush overlays with egui. Use the existing vector path for
captures, hardware adapters, small charts, and charts beyond the texture
size limit.

## Alternatives

- Sample fewer lines in every frame on software adapters. This would
  also reduce the detail available when inspecting a chart at rest.
- Adjust the presentation mode or wait for the old frame earlier. This
  would leave the preceding frame's rasterization work on the queue.

## Consequences

Dense steady frames submit a textured quad for the trial lines. The
background rasterizer can produce slightly different antialiasing, and
changing the study, brush, or line settings briefly shows a preview.
The texture uses at most two million pixels per visible chart and is
released when the canvas culls the chart.
