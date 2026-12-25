# Save projects as ZIP archives

Use one uncompressed ZIP archive per explicit save. Support ZIP64 for large projects. Write a complete replacement even for a rename.

In the [macOS comparison](../project-file-comparison.md#full-device-flush-on-macos), saving one rename in a 553 MiB project with 64 two-input sweeps took 250 to 290 ms for ZIP and 14 to 17 ms for SQLite with a full device flush requested. An interrupted SQLite transaction could leave the database dependent on a separate rollback journal. The previous ZIP remained safe to copy on its own. We accept the extra write time and space for a second copy during a save. Revisit incremental saves if larger projects or slower disks make explicit saves disruptive.

## Version 1

Use a UTF-8 `manifest.json` at the root and stored binary entries under `data/`. Give each array a unique entry name independent of user labels. The manifest identifies the format as `audio-toolkit` and carries an integer format version, project identity, snapshot revision and project sample rate. Each array reference gives its entry name, encoding and element count.

- Store each [recording](0003-retain-recordings-independently-of-analysis.md) once by stable identity. Keep its actual rate, frame count, acquisition settings, stream descriptions, ordered channel identities, timing, warnings and exact aligned input arrays. For sweeps, include the output route, resolved stimulus settings and actual playback array. A live recording can omit playback.
- Give each measurement its own identity, ordered [direct source links](0004-keep-direct-sources-of-derived-results.md), channel roles, timing reference, analysis version, parameters and status. Two measurements can point to the same recording. Store the successful result with the parameters that produced it. A recording can await analysis or retain a failure without a result. An interrupted retry leaves any prior successful result intact.
- Keep trace definitions, folder order, names and project display settings separate from numerical results. Embed calibration data needed offline. Exclude device handles, active jobs and machine preferences. Later processing chains can have their own identities, ordered operations and versioned parameters. Link users of a shared chain by identity.

Encode [samples and results](0006-use-double-precision-for-offline-analysis.md) in little-endian IEEE 754, without padding. Preserve the exact bits. Use round-trip precision for finite floating-point settings in JSON.

| Array | One element, in file order |
| --- | --- |
| Playback or one input | One `f32` sample |
| Transfer | `f64` hertz, one status byte, `f64` real part, `f64` imaginary part |
| Impulse | `f64` seconds, `f64` relative amplitude |

Transfer status 0 means measured, 1 means weak excitation and 2 means no excitation. Preserve the ratio for 0 and 1. Write two positive zeros for 2 and treat the ratio as absent. Keep the native frequency grid and impulse even when a trace is hidden. Derive magnitude and phase from the [stored transfer estimates](../sweep-analysis.md#measured-transfer-function).

## Open and migrate

Read entries by name without extracting paths. Check the format and version before loading arrays. Reject unsupported versions with the file version and supported range. Bump the format version whenever an older writer would lose information or misinterpret a change. Keep the analysis version independent. A saved result remains viewable when its algorithm is unavailable. Reanalysis requires an explicit request.

Read each supported older schema into a temporary project and migrate one version at a time in memory. Preserve identities, links and numerical values. Never guess missing results or rewrite on open. The next explicit save writes the current format.

Bound entry counts and sizes before allocation. Check lengths with overflow-safe arithmetic, ZIP checksums, status codes, channel alignment, unique names and identities, and valid, acyclic source links. Reject missing entries and unknown required encodings. Only replace the open project after validation succeeds. Opening needs no devices, external calibration files or analysis work.

## Save and recover

Save a fixed project revision. Write a unique sibling temporary file, finish the ZIP directory, flush and sync the file, then atomically replace the destination. Never delete the old file first. Sync the containing directory where supported. Fail safely on filesystems without safe replacement. Cancellation or failure before replacement leaves the destination alone. If durability is uncertain after replacement, report the error and retain recovery data.

[Project storage](https://github.com/ForsakenHarmony/audio-toolkit/issues/79) reports the project, revision and outcome. Only a successful save covers that revision. Later edits stay dirty. [Recovery](https://github.com/ForsakenHarmony/audio-toolkit/issues/82) protects completed recordings before analysis and subsequent edits incrementally in a separate application directory. Copies can share a project identity and revision even after their edits diverge. Track recovery by editing session as well. Clear only the revisions in that session covered by a successful save or intentional discard. A temporary ZIP is disposable.
