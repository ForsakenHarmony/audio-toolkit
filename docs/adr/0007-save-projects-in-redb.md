# Save projects in redb

Use one [redb](https://github.com/cberner/redb) database per project. Commit each explicit save in one transaction. A rename changes only the manifest. Adding a sweep writes the new arrays and the manifest together. Opening the file restores the saved results without rerunning analysis.

[Saving after each of 64 sweeps](../project-file-comparison.md#incremental-saves) wrote 568 MiB through redb. Rewriting all the arrays on every save would have written 17.56 GiB. SQLite also saved small edits quickly, but copying its main file after an interrupted transaction exposed uncommitted changes. The redb copies recovered complete revisions without a separate journal. We accept the extra space for unused pages and the cost of checking the file on open.

## Version 1

Use the redb v3 file format tested with redb 5.0.1. Keep the project format version independent of the database format and the analysis version.

- The `manifest` table holds a single UTF-8 JSON document under the string key `manifest`. Use `&str` keys and `&[u8]` values. Include the format identifier `audio-toolkit`, integer project format version, project identity, snapshot revision and project sample rate.
- The `arrays` table maps `u64` keys to uncompressed `&[u8]` values. Use the high 32 bits for the array ID and the low 32 for the zero-based chunk index. The manifest gives each array's ID, encoding, element count and full chunk size in bytes.

Pack as many whole elements as fit in 261,888 bytes. This leaves at least 256 bytes below 256 KiB for overhead. [Using the full 256 KiB nearly doubled file length in a test](../project-file-comparison.md#chunk-size-and-write-volume). Only the last chunk may be short. An empty array has no chunks. Reject chunk sizes that disagree with the encoding and counts that exceed the key space.

### Project contents

- Store each [recording](0003-retain-recordings-independently-of-analysis.md) once by stable identity. Keep its actual rate, frame count, acquisition settings, stream descriptions, ordered channel identities, timing, warnings and exact aligned input arrays. For sweeps, include the output route, resolved stimulus settings and actual playback array. A live recording can omit playback.
- Store the recording's capture time as whole seconds and fractional nanoseconds from the Unix epoch. Set `before_epoch` for earlier times. Preserve all nine fractional digits even on systems whose clocks have lower resolution.
- Keep speaker identity, position name, horizontal and vertical angles, distance and notes with each measurement. Preserve the difference between an unset coordinate and zero.
- Give each measurement its own identity, ordered [direct source links](0004-keep-direct-sources-of-derived-results.md), channel roles, timing reference, analysis version, parameters and status. Two measurements can point to the same recording. Store the successful result with the parameters that produced it. A recording can await analysis or retain a failure without a result. An interrupted retry leaves any prior successful result intact.
- Keep trace definitions, folder order, names and project display settings separate from numerical results. Embed calibration data needed offline. Exclude device handles, active jobs and machine preferences. Later processing chains can have their own identities, ordered operations and versioned parameters. Link users of a shared chain by identity.

Encode [samples and results](0006-use-double-precision-for-offline-analysis.md) in little-endian IEEE 754, without padding. Preserve the exact bits. Use round-trip precision for finite floating-point settings in JSON.

| Array | One element, in file order | Elements per full chunk | Bytes per full chunk |
| --- | --- | ---: | ---: |
| Playback or one input | One `f32` sample | 65,472 | 261,888 |
| Transfer | `f64` hertz, one status byte, `f64` real part, `f64` imaginary part | 10,475 | 261,875 |
| Impulse | `f64` seconds, `f64` relative amplitude | 16,368 | 261,888 |

Transfer status 0 means measured, 1 means weak excitation and 2 means no excitation. Preserve the ratio for 0 and 1. Write two positive zeros for 2 and treat the ratio as absent. Keep the native frequency grid and impulse even when a trace is hidden. Derive magnitude and phase from the [stored transfer estimates](../sweep-analysis.md#measured-transfer-function).

## Open and migrate

Open read-only with [integrity checking](https://docs.rs/redb/5.0.1/redb/struct.Builder.html#method.set_check_integrity_on_open). This verifies the checksums of the committed pages. If an interrupted save requires repair, open a private writable copy with the same integrity check enabled. Let redb repair the copy and validate the recovered revision. Leave the source untouched. Report any failure and keep the open project intact.

Check the format identifier and project version before decoding arrays. Reject unsupported versions with the file version and supported range. Bound counts and lengths before allocating. Check byte lengths with overflow-safe arithmetic, complete chunk sequences, transfer statuses, channel alignment, unique identities and acyclic source links. Reject missing sources and unknown encodings. Only replace the open project after validation succeeds. Opening needs no devices, external calibration files or analysis work.

Bump the project version whenever an older writer would lose information or misinterpret a change. Migrate supported older schemas one version at a time in memory. Preserve identities, links and numerical values. A saved result remains viewable even if its algorithm is unavailable. Reanalysis requires an explicit request.

Keep fixtures for every released format. Before upgrading redb, check both the file and table encodings against those fixtures. The [redb changelog](https://docs.rs/crate/redb/5.0.1/source/CHANGELOG.md) records changes to both. Retain a compatible reader for supported older files. If the engine cannot read a file, report that separately from a project version error.

## Save and recover

Save a fixed project revision. Open an existing project for writing only during a save. Exclude other writers and check the file's identity and external changes before giving redb write access. If the file changed or its identity is uncertain, stop the in-place save and preserve the edits.

On routine saves to the unchanged file, leave `set_check_integrity_on_open` off. A [plain writable open](https://docs.rs/redb/5.0.1/redb/struct.Database.html#method.open) trusts the file and may panic on undetected corruption. A matching project revision alone cannot rule out external changes. If corruption is suspected, require a checked read-only open before proceeding.

On macOS and Linux, watch an existing destination before verifying it and until the writer closes or replaces it. If the watch cannot start, leave the destination untouched. The watch on the temporary file is optional because the writer holds a lock and checks the whole-file digest before and after the rename.

For Save As to a new name, try `persist_noclobber` first. If it succeeds, no destination watch is needed. If it reports an unsupported operation or a Unix permission denial, try to reserve the name by creating an empty file exclusively. Replacing that file requires the same checks as replacing any existing destination. If the watch fails, remove the reservation only if it still belongs to this save and remains empty.

Unix locks require cooperating writers. Use a whole-file digest on Windows, when timestamps are coarse or when no watch covered the interval between saves. This costs extra reads on large projects but still lets a rename reuse every recording.

Use immediate durability and [quick repair](https://docs.rs/redb/5.0.1/redb/struct.WriteTransaction.html#method.set_quick_repair). Quick repair enables [two-phase commit](https://docs.rs/redb/5.0.1/redb/struct.WriteTransaction.html#method.set_two_phase_commit), which flushes the new data before making the revision current and syncs again afterwards.

Store changed results under new array IDs. Remove chunks only when no object in the new revision references them. Commit these changes and the new manifest together. Abort on cancellation before commit. After commit, explicitly [close the database](https://docs.rs/redb/5.0.1/redb/struct.Database.html#method.close) and check the result before reporting success. If commit or close fails, report a failed save and retain recovery data. The revision may already be on disk. Check it before retrying.

For a first save, Save As, or the first explicit save after repair or migration, write a complete snapshot to a unique sibling temporary file. Sync and close it before atomic replacement. Recheck the destination for external changes before replacing it. Never delete the destination first. Verify the staged file's identity and whole-file digest again after the rename. If confirmation fails, only retry against the same file with the same contents. Sync the containing directory where supported. Only copy a project once the writer has closed. Even an idle writable handle can leave a copy needing repair.

[Project storage](https://github.com/ForsakenHarmony/audio-toolkit/issues/79) reports the project, revision and outcome. Only a successful save covers that revision. Later edits stay dirty. [Recovery](https://github.com/ForsakenHarmony/audio-toolkit/issues/82) protects completed recordings before analysis and subsequent edits incrementally in a separate application directory. Copies can share a project identity and revision even after their edits diverge. Track recovery by editing session as well. Clear only the revisions in that session covered by a successful save or intentional discard.

## Space and compression

Use [explicit compaction](https://docs.rs/redb/5.0.1/redb/struct.Database.html#method.compact) separately from routine saves. Finish active transactions and release savepoints first. [Balanced mode](https://docs.rs/redb/5.0.1/redb/enum.CompactionMode.html) reclaims free pages at the end after moving data forward. Maximum mode also packs partially filled pages. Compaction can help when preparing a copy for sharing. It takes time and does not compress the samples.

redb 5.0.1 has no built-in value compression. Version 1 stores the exact array bytes. A later format could specify a lossless codec per chunk if measurements justify the extra work.
