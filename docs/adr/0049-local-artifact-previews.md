# ADR-0049: Local artifact previews

Status: Accepted
Date: 2026-12-19

## Context

Optuna files can have extensionless storage IDs. The original filename
and MIME type determine the viewer. Users want to inspect tabular results
alongside trial details and keep a model visible while comparing designs.

## Decision

Show bounded CSV and JSONL tables inside Trial Details using the existing
CSV parser and serde_json. Open STL and OBJ in a separate instance of the
desktop executable. Decode each format in tdashboard-io with mesh-loader,
enabling only its STL and OBJ features. Provide a normalized triangle list
to a single egui/wgpu viewer that shares the dashboard's 3D camera controls.
Ignore external materials and textures.

## Alternatives

A browser runtime would introduce another rendering stack. Separate format
libraries would add dependencies. Maintaining custom parsers for binary
and text STL and indexed OBJ would duplicate established decoding logic.

## Consequences

The viewer owns its event loop and depth buffer. Each open model uses a
separate GPU context. The only additional package is mesh-loader. Table
previews accept 8 MiB, 100 columns and the first 1,000 data rows. Model
previews accept 64 MiB and 2 million triangles. Playback and 3DM preview
are out of scope. A future 3DM decoder remains undecided.
