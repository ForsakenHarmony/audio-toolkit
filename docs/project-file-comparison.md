# Project files for sweep collections

[ADR 0007](adr/0007-save-projects-in-redb.md) chooses redb for [issue #78](https://github.com/ForsakenHarmony/audio-toolkit/issues/78). It supports incremental saves and keeps the data needed to recover an interrupted save in one file. The ZIP experiment kept the previous archive safe by writing a full replacement. SQLite needed a separate rollback journal in the interruption experiment.

## Incremental saves

In a Rust experiment I saved after each of 64 two-input sweeps, then renamed the first sweep five times. Each save replaced the manifest. Adding a sweep inserted only its new arrays.

| Operation | Saves | Median time | Median bytes written |
| --- | ---: | ---: | ---: |
| Add one sweep after the first | 63 | 33.1 ms | 8.91 MiB |
| Rename with 64 sweeps | 5 | 28.1 ms | 330 KiB |

Including the first save and excluding renames, redb wrote 567.7 MiB. A full rewrite would write at least 17.56 GiB of array data alone. That estimate counts 9,065,491 bytes per sweep times the sum of 1 through 64. A wrapper counted bytes sent to [redb's file backend](https://docs.rs/redb/5.0.1/redb/trait.StorageBackend.html#tymethod.write). Physical disk traffic can differ.

After the renames, the file length was 1,105.5 MiB. APFS reported 558.6 MiB allocated. A copy that fills sparse regions could use the full length. One [balanced compaction](https://docs.rs/redb/5.0.1/redb/enum.CompactionMode.html) took 753 ms and reduced the length to 558.4 MiB. The manifest and every array still matched. File growth depends on the sequence of writes.

## Complete projects

The following runs wrote all sweeps at once, reopened the file and then saved a rename. Times are medians in milliseconds over three runs. Memory columns give the highest process resident set in MiB across those runs, including resident arrays and runtime overhead. Size is logical file length in MiB after the first save.

The redb rows include full device flush requests on macOS. ZIP and SQLite used plain `fsync` in this table. See the [full flush comparison](#full-device-flush-on-macos) for the corresponding ZIP and SQLite times. The Rust and Python experiments also differ in runtime and integrity checks. Use the timings to gauge costs within each implementation. The write counts and interruption tests drove the decision.

| Sweeps | Inputs | Format | Size | First save | Open | Rename and save | Peak save | Peak open | Peak rename |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | redb | 9.00 | 67.0 | 3.0 | 26.8 | 18 | 24 | 10 |
| 1 | 1 | ZIP | 7.62 | 3.1 | 1.5 | 3.3 | 24 | 24 | 24 |
| 1 | 1 | SQLite | 7.65 | 17.5 | 2.5 | 0.8 | 40 | 30 | 24 |
| 1 | 2 | redb | 9.00 | 66.7 | 3.9 | 25.9 | 20 | 21 | 11 |
| 1 | 2 | ZIP | 8.65 | 2.9 | 1.7 | 3.8 | 24 | 25 | 25 |
| 1 | 2 | SQLite | 8.68 | 35.9 | 2.7 | 0.7 | 42 | 32 | 25 |
| 12 | 1 | redb | 145.00 | 202.4 | 51.9 | 24.5 | 159 | 254 | 95 |
| 12 | 1 | ZIP | 91.45 | 19.2 | 15.0 | 21.6 | 108 | 108 | 108 |
| 12 | 1 | SQLite | 91.61 | 199.3 | 29.3 | 0.9 | 221 | 141 | 109 |
| 12 | 2 | redb | 145.00 | 209.9 | 54.8 | 25.8 | 166 | 157 | 107 |
| 12 | 2 | ZIP | 103.76 | 25.5 | 16.7 | 24.5 | 120 | 120 | 121 |
| 12 | 2 | SQLite | 103.94 | 180.4 | 29.9 | 0.9 | 222 | 151 | 121 |
| 64 | 1 | redb | 580.00 | 621.7 | 216.3 | 27.5 | 582 | 571 | 493 |
| 64 | 1 | ZIP | 487.73 | 96.3 | 79.1 | 120.1 | 507 | 507 | 507 |
| 64 | 1 | SQLite | 488.53 | 873.5 | 129.0 | 1.0 | 704 | 567 | 507 |
| 64 | 2 | redb | 580.00 | 707.2 | 263.1 | 27.5 | 704 | 799 | 559 |
| 64 | 2 | ZIP | 553.36 | 213.7 | 87.2 | 258.2 | 573 | 572 | 573 |
| 64 | 2 | SQLite | 554.29 | 949.4 | 145.8 | 0.8 | 724 | 640 | 573 |

For 12 two-input sweeps, ZIP with Deflate level 1 reduced the file to 80.27 MiB. The first save took 1,874 ms, open took 215 ms and the rename took 1,906 ms. ZIP compresses entries independently. The simulated signals include long silent intervals. Even here, saving 23.5 MiB cost almost two seconds per save.

### Chunk size and write volume

I varied the chunk size for a first save of 12 two-input sweeps. With 261,888-byte chunks, the file measured 145 MiB and redb wrote 209.4 MiB through the file backend. With 262,144-byte chunks, the file measured 273 MiB and redb wrote 407.4 MiB. Both reopened with identical arrays.

The original experiment split transfer points across chunks. [Version 1](adr/0007-save-projects-in-redb.md#version-1) rounds transfer chunks down to 261,875 bytes to keep each point together. In a separate test writing only the arrays for the same 12-sweep workload, both layouts produced the same file length and write volume.

Even with the smaller chunks, a complete snapshot can write about twice the size of its arrays. In three runs, the first save of 63 two-input sweeps wrote 1,099.2 MiB each time for 544.7 MiB of arrays. Budget for this cost on Save As and after repair or migration.

### Full device flush on macOS

The [redb file backend](https://github.com/cberner/redb/blob/5b78ec8227d473b9db7cc85e91befc460df82c98/src/tree_store/page_store/file_backend/optimized.rs#L334-L337) calls `File::sync_data`. [Rust 1.100.1 on macOS](https://github.com/rust-lang/rust/blob/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/std/src/sys/fs/unix.rs#L1280-L1287) requests `F_FULLFSYNC` for that call. The redb rename in the 64-sweep, two-input case took a median of 27.5 ms.

I repeated that case for ZIP and SQLite three times with `F_FULLFSYNC` on each staged file and SQLite's `fullfsync=ON`. Median first saves took 229 ms for ZIP and 1,091 ms for SQLite. ZIP renames took 250 to 290 ms with a median of 256 ms. SQLite renames took 14 to 17 ms with a median of 15 ms. For comparison, the three plain `fsync` ZIP renames took 117 to 751 ms. These timings describe one disk and workload.

## How to repeat the comparison

Use the [headless example](../crates/audio-toolkit-analysis/examples/headless.rs) at `d066dcd` with the default sweep at 48 kHz. For sweep index `i` starting at zero, set up two fake connections on output 0. Give input 0 a delay of `512 + i` frames and taps `[0.125, 0.25, 0.125]`. Give input 1 a delay of 48 frames and gain 0.8. Retain the second channel only for the two-input case. Run `SweepAnalysis::new(0)` once per sweep with generated playback as the reference. The second input adds storage only.

Pack the arrays as in [version 1](adr/0007-save-projects-in-redb.md#version-1). Each input and the playback stream have 268,800 frames including 100 ms of lead-in, five seconds of sweep and 500 ms of tail. Each result has 218,235 transfer bins and 24,001 impulse points. Use a compact JSON manifest with project identity, version, revision, rates, sweep names and indices, frame counts, channel names, settings, warnings, analysis version, roles, timing, source and result counts. The benchmark uses predictable array names and a subset of project metadata.

Run each operation in a fresh process. These runs used local APFS on arm64 macOS 15.8.5 with a warm filesystem cache.

These measurements cover storage with packed buffers. They exclude capture, analysis, conversion to domain types, directory sync and UI work. Measure again in the application before budgeting memory or latency, especially for cold reads, slower media and larger projects.

### redb

Use a release build with redb 5.0.1, a 32 MiB cache, immediate durability and quick repair. Use separate tables for the manifest and arrays. Split each array into chunks of up to 261,888 bytes. Preload packed buffers before writes. Enable `set_check_integrity_on_open` on read-only opens and writable repair copies. Leave it off when reopening an unchanged file for a save. Enabling it on a writable open makes [redb rebuild the allocator and commit](https://github.com/cberner/redb/blob/5b78ec8227d473b9db7cc85e91befc460df82c98/src/db.rs#L1821-L1869) even for a clean file. The benchmark excludes external change detection.

1. Time the first save from JSON serialization through creating a sibling file, committing, closing and renaming it. Time an edit through opening the existing database, replacing the manifest, committing and closing. The incremental experiment above used pre-serialized manifests and wrote directly to the new file on the first save.
2. For the open column, open read-only with integrity checking, parse the manifest, assemble all arrays in memory and close. Exclude the later verification open after the rename.
3. Compare the manifest and every array byte after open and after the edit. The open timer includes the manifest check. The process peak from `wait4` includes the subsequent byte comparison. The incremental experiment checked eight milestones during growth and the final rename.

### ZIP and SQLite

Use Python 3.15.3. Alternate format order between runs. The ZIP and SQLite runs in the table used plain `fsync` with SQLite's `fullfsync` off.

1. Preload packed arrays for writes. Time with `perf_counter_ns` starting before manifest serialization. Use `zipfile` with stored entries or SQLite 3.55.0 with 4 KiB pages, `journal_mode=DELETE` and `synchronous=FULL`. In ZIP, write the manifest first and each array as a separate entry. In SQLite, insert the manifest as one blob and each named array as a separate blob in a second table. Commit both tables together. For both first saves, close, sync the sibling file with `fsync` and call `os.replace`.
2. Load Python modules and the ZIP filename codec before timing. Use a simple read-only SQLite URI such as `file:project.db?mode=ro`. Open read-only, parse the manifest and load all arrays into memory. Include open and close in the time. ZIP checks entry CRCs. SQLite reads all array rows without a separate integrity scan.
3. Rename the first sweep and advance the revision. Repeat the ZIP save or update only the SQLite manifest row in one transaction, including connection setup, commit and close.
4. Record `getrusage(RUSAGE_SELF).ru_maxrss` before verification. Outside the timed operations, compare metadata and every array byte against the fixtures after open and after the edit.

## Interruption and compatibility checks

All three formats reopened with identical metadata and arrays after copying a closed two-sweep, two-input file alone. The following process kills used local files. They do not simulate power loss or verify replacement semantics on other platforms.

- Copied a 12-sweep redb file with an idle writable handle, first just after opening it and then after committing a rename. Both copies returned `RepairAborted` on read-only open. A copy made after closing the writer opened read-only and contained the rename.
- Added a third sweep to a two-sweep redb project. Killed the writer with `SIGKILL` after the first commit sync in one run and after the second in another. Copied just the data file before reopening the original. Both read-only opens returned `RepairAborted`. Opening each copy with write access and integrity checking allowed repair. A subsequent read-only open recovered the original two sweeps in the first case and all three in the second. Both manifests and all arrays matched their expected revisions.
- Repeated the redb copy test during [balanced compaction](https://docs.rs/redb/5.0.1/redb/enum.CompactionMode.html) of a 12-sweep, two-input file. In 20 separate runs, killed the process after successive calls to the file backend's `sync_data` inside `compact`. All 20 copies needed writable repair. After repair each manifest and every array matched the original.
- Killed the ZIP writer with `SIGKILL` after six of ten arrays in the sibling file. The original stayed byte-identical and a copy opened at revision 1. In a separate 12-sweep experiment, appending a new manifest in place with Python's ZIP append mode overwrote the old directory. Killing the writer after syncing the new entry but before closing left an unreadable archive.
- Killed the SQLite writer after changing the manifest and zeroing the array blobs in one uncommitted transaction to force dirty pages to disk. Copying only the database exposed revision 2 with nine of ten arrays changed. Opening the original with its [rollback journal](https://www.sqlite.org/howtocorrupt.html#_deleting_a_hot_journal) restored revision 1 and every original byte of the arrays. The integrity check passed. Staging a complete database would also protect the original but would give up the in-place update measured here.
- For each format, tried a synthetic version 0 with `sample_rate` in place of `rate`. Renaming the field in memory and advancing the version reproduced the current metadata with identical arrays. The reader rejected synthetic version 2 before loading arrays. Both source files remained byte-identical. These fixtures exercise version handling. Version 1 is the first planned release.
