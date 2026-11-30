# ADR-0030: Place plot legends using rendered series

Status: Accepted
Date: 2026-11-30

## Context

Many interactive 2D plots use egui_plot's native legend at the upper right.
The same position can obscure the best-value line in a maximization history or
cover dense data in other charts. Pan, zoom, and series visibility change what
the legend can obscure.

## Decision

Choose among the four native legend positions using the rendered series shapes
and the measured legend rectangle. Score the visible marks on the final plot
transform. Keep the existing position when it ties for the fewest overlaps or
when the pointer is on the legend. Apply placement on the next frame through
the native plot builder, which retains its series visibility and hover state.

## Alternatives

- Select a corner using the objective direction. This handles typical history
  lines but cannot account for other series, zoom, or different chart types.
- Pass source data to a separate placement algorithm. Each chart would have to
  describe how its own series render and mirror the plot's visibility and
  viewport handling.
- Replace the native legend or fork egui_plot for same-frame placement. Both
  options incur ongoing maintenance to retain native legend behavior.

## Consequences

The shared helper uses egui's paint list and relies on egui_plot drawing its
series between grid lines and hover guides, with the legend painted afterward.
The rendered-plot tests cover this integration. A changed corner needs one
repaint, and labels can stay in place while they are being used.
