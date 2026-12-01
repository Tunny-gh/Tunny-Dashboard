# ADR-0034: Share recorded JSON with Study tables

Status: Accepted
Date: 2026-12-01

## Context

Optuna Journal user attributes can contain large arrays and strings. Each
streaming batch rebuilds the Study table from an immutable input. Deep copies
of the same attribute payload across the replay builder, table rows, and
table columns made the GUI thread stall during this rebuild. Formatting the
same payload for visible Trial Table cells added work on every frame.

## Decision

Move decoded attributes out of Journal records and share immutable JSON
values between the Study input and its table projections. Keep typed numeric
and text columns and the existing JSON rendering of nonfinite observations.
Keep Trial Table cell and hover previews bounded. Trial Details and table CSV
exports can access the original values.

## Alternatives

- Store only the formatted attribute text in the table. This would lose type
  information used for expanded array columns and require additional lookups
  for full-value exports.
- Cache formatted values for every trial. This would trade frame work for
  additional loading time and memory, including for cells the user may never
  see.

## Consequences

Overlapping Study and table revisions can retain the same allocation for an
unchanged attribute. Table filtering preserves the shared value and its
association with the trial. Trial Table limits the amount of attribute data
it formats per visible cell.
