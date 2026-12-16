# ADR-0038: Use primary drag for trial selection in 2D plots

Status: Superseded by ADR-0045
Date: 2026-12-01

## Context

The canvas uses left drag to select widgets. Its 2D plots assign the same
gesture to box zoom, and Pareto Scatter 2D requires Shift to select trials.
Adding trial selection to more plots makes this difference more noticeable.

## Decision

Use left drag to select trials in 2D plots that support trial selection.
Navigate those plots with wheel zoom, right-drag pan, and double-click reset.
Each plot offers Rectangle and Lasso in its Selection menu and starts in
Rectangle mode. The active tool belongs to the plot instance.

## Alternatives

- Assign box zoom to Shift+left drag. This preserves direct zoom to a
  rectangular area and adds a modifier gesture alongside wheel zoom.
- Keep box zoom on left drag and require Shift for trial selection. This
  preserves the previous plot gestures and makes selection behave differently
  on plots and on the canvas background.
- Put one shared tool switch in the canvas toolbar. This reduces repeated
  controls and makes a tool change apply to every plot on the canvas.

## Consequences

Left drag selects widgets on the canvas background and trials in supported
plots. Users zoom to a region with the wheel and pan as needed. Each plot
can use the tool suited to its data and shows the active tool in its menu.
