# ADR-0032: Scope trial selection to canvas groups

Status: Accepted
Date: 2026-11-30

## Context

Brushing trials and highlighting an individual trial used to affect every
widget. Groups let users explore different subsets of the same Study side by
side. The left panel and selected-trial export also need a target once each
group can show a different subset.

## Decision

Store the selection, highlight, and parameter filters on the canvas group or
ungrouped widget that owns them. Widgets resolve their scope from placement
membership, including when maximized. The left panel and selected-trial export
use the scope selected on the canvas when exactly one scope is selected.
Session files save parameter filters with their scope. Trial IDs used for
brushing and highlighting are transient. Pins remain Study-wide bookmarks.

[ADR-0040](0040-decouple-canvas-group-layout-from-filter-sharing.md) adds
independent filtering for grouped widgets and moves group filter controls
to the group tab.

## Alternatives

Store selections in an app-wide map keyed by group ID. This would require
stable group identifiers and cleanup when groups merge or disappear. Storing
the selection with its owner ties its lifetime to the existing layout.

## Consequences

New groups start with an empty selection. Added widgets adopt the group's
selection, and detached widgets start with an empty selection of their own.
Merging groups keeps the first group's selection alongside its name and color.
Reloading a Study drops missing trial IDs and reapplies each scope's filters.
A legacy session's global filter ranges have no corresponding canvas scope.
