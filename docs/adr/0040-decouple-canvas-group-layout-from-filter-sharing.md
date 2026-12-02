# ADR-0040: Decouple canvas group layout from filter sharing

Status: Accepted
Date: 2026-12-01

## Context

[ADR-0032](0032-scope-trial-selection-to-canvas-groups.md) made group
membership the basis for trial selection. Users also group widgets to move
them together while exploring a different subset in each widget.

## Decision

Give each canvas group a Share Filters setting, enabled by default. With
sharing enabled, members use the group's trial selection. With sharing
disabled, each member uses its own trial selection. Members move together
in either mode. Switching between modes restores the previously held trial
selection for the active scope.

Put Share Filters, Undo Selection, Redo Selection, and Clear Selection in
the group tab's filter menu. Disable the group-level selection actions while
filter sharing is off. Give independent widgets access to their own history
through their Selection menu.
Keep multiple changes per scope and make Clear Selection undoable. Save
the sharing setting with the layout. Keep trial selections and their history
in the running session.

Remove the canvas left panel along with its parameter range sliders, Study
Info section, and single-objective Convergence card.

## Alternatives

- Tie filter sharing to group membership and require users to ungroup
  widgets to filter them independently. This keeps scope resolution simple
  and removes the ability to move the widgets together during independent
  exploration.
- Clear the destination scope when switching modes. This starts each mode
  from all trials and makes users repeat their previous selections when they
  switch back.
- Use the left panel for group filter controls. This keeps filter controls
  in a single global location and requires users to select the target group
  on the canvas before operating on it.

## Consequences

Groups can serve as a shared filtering scope or as a layout unit for widgets
with independent selections. Users can switch between the two while keeping
their work in each mode. The group tab is the entry point for group-level
selection actions.
