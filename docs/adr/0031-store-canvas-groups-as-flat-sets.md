# ADR-0031: Store canvas groups as flat sets of widget IDs

Status: Accepted
Date: 2026-11-30

## Context

The canvas stores widget positions in world coordinates. Each placement has an
ID that also identifies its settings and rendering layer. Grouping needs to
move placements together and survive a session save and reload.

## Decision

Store each group as a name, a set of placement IDs, and an optional RGB color
in the canvas layout. Groups without a custom color use the theme's sand color.
Each placement belongs to at most one group and keeps its own world position.
Selecting any part of a group with the marquee selects all its members.
Grouping a selection that includes existing groups merges their members into
a single group and keeps the name and color of the first group in layout order.
Membership commands use one selected group and individually selected widgets.
Adding uses selected ungrouped placements. Detaching uses selected members of
that group. The distinction lets a group remain selected while editing only
some of its members. Membership changes preserve the group's name and color.
The marquee, selections, and unsaved rename text are transient.

## Alternatives

Model groups as containers with child coordinates relative to a group origin.
Containers would support nesting and group-wide transforms, but grouping and
ungrouping would require coordinate conversion and changes to how the canvas
renders, fits, and captures widgets.

## Consequences

A drag that begins in the tinted space of a group applies the same displacement
to every member. Dragging a widget by its title bar moves that widget. The group
boundary follows the current positions and dimensions of its members, so an
individual move or resize updates the area available for moving the group. A
group with one member can receive new widgets. Detaching or closing the final
member dissolves the group.
