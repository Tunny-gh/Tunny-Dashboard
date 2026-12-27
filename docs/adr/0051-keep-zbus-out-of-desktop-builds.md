# ADR-0051: Keep zbus out of desktop builds

Status: Proposed
Date: 2026-12-27

## Context

[RUSTSEC-2026-0724](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0724.md)
affects the D-Bus connection in zbus 5.16.0. The
[upstream fix](https://github.com/z-galaxy/zbus/pull/2251) shipped in 6.9.0.
Both the old file dialog backend and the Unix AccessKit adapter used zbus 5
on Linux and BSD. Neither path was active in the Windows x64 or Apple
Silicon release builds.

## Decision

Use rfd 0.18 for file dialogs and enable native AccessKit integration only
on Windows and macOS. Keep Linux available for CI checks. Check each
target separately before excluding this one advisory from cargo audit.
Resolving Windows and Linux together unifies features and selects the
Unix adapter even though individual builds omit it.

## Alternatives

The locked Unix adapter requires zbus 5 and cannot resolve 6.9.0.
Disabling AccessKit everywhere would remove assistive technology support
on both release platforms. An unconditional audit exception would allow
zbus to return unnoticed.

## Consequences

Linux and BSD builds lose native screen reader integration. The shared
lockfile retains the Unix adapter through accesskit_winit. The audit
fails if zbus becomes active on a checked target or a dependency tree
cannot be resolved. Review the target list before supporting another
platform. Remove the exception when the adapter drops zbus or accepts a
patched version.
