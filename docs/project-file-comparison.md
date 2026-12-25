# Project files for sweep collections

[Issue #78](https://github.com/ForsakenHarmony/audio-toolkit/issues/78) asks whether explicit saves need incremental writes. [ADR 0007](adr/0007-save-projects-as-zip-archives.md) chooses a full ZIP replacement. SQLite made small edits cheaper. The deciding case was copying one file after a writer stopped mid-save.

## Results

Times are medians in milliseconds over three runs. Memory columns give the highest process resident set in MiB across those runs, including the interpreter and resident arrays. File size is in MiB after the first save. The table uses plain `fsync` with SQLite's `fullfsync` off. These runs did not request a full device flush.

| Sweeps | Inputs | Format | Size | First save | Open | Rename and save | Peak save | Peak open | Peak rename |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | ZIP | 7.62 | 4.4 | 2.6 | 4.5 | 26 | 26 | 26 |
| 1 | 1 | SQLite | 7.65 | 17.0 | 53.8 | 1.0 | 40 | 50 | 25 |
| 1 | 2 | ZIP | 8.65 | 4.5 | 2.9 | 4.9 | 26 | 27 | 27 |
| 1 | 2 | SQLite | 8.68 | 20.4 | 57.0 | 0.8 | 43 | 49 | 26 |
| 12 | 1 | ZIP | 91.45 | 22.6 | 15.9 | 21.7 | 110 | 109 | 110 |
| 12 | 1 | SQLite | 91.61 | 175.5 | 80.3 | 1.1 | 225 | 162 | 109 |
| 12 | 2 | ZIP | 103.76 | 25.8 | 18.6 | 25.8 | 123 | 122 | 122 |
| 12 | 2 | SQLite | 103.94 | 193.1 | 83.2 | 0.9 | 251 | 169 | 122 |
| 64 | 1 | ZIP | 487.73 | 104.3 | 79.5 | 104.7 | 508 | 508 | 508 |
| 64 | 1 | SQLite | 488.53 | 845.8 | 190.3 | 1.2 | 719 | 597 | 508 |
| 64 | 2 | ZIP | 553.36 | 127.3 | 89.3 | 243.4 | 575 | 574 | 575 |
| 64 | 2 | SQLite | 554.29 | 961.4 | 202.0 | 1.2 | 724 | 664 | 573 |

For 12 two-input sweeps, ZIP with Deflate level 1 reduced the file to 80.27 MiB. The first save took 1,874 ms, open took 215 ms and the rename took 1,906 ms. ZIP compresses entries independently. The simulated signals include long silent intervals. Even here, saving 23.5 MiB cost almost two seconds per save.

### Full device flush on macOS

I repeated the 64-sweep, two-input case three times with `F_FULLFSYNC` on each staged file and SQLite's `fullfsync=ON`. Median first saves took 229 ms for ZIP and 1,091 ms for SQLite. ZIP renames took 250 to 290 ms with a median of 256 ms. SQLite renames took 14 to 17 ms with a median of 15 ms. For comparison, the three plain `fsync` ZIP renames took 235 to 256 ms. These timings describe one disk and workload.

## How to repeat the comparison

Use the [headless example](../crates/audio-toolkit-analysis/examples/headless.rs) at `d066dcd` with the default sweep at 48 kHz. For sweep index `i` starting at zero, set up two fake connections on output 0. Give input 0 a delay of `512 + i` frames and taps `[0.125, 0.25, 0.125]`. Give input 1 a delay of 48 frames and gain 0.8. Retain the second channel only for the two-input case. Run `SweepAnalysis::new(0)` once per sweep with generated playback as the reference. The second input adds storage only.

Pack the arrays as in [version 1](adr/0007-save-projects-as-zip-archives.md#version-1). Each input and the playback stream have 268,800 frames including 100 ms of lead-in, five seconds of sweep and 500 ms of tail. Each result has 218,235 transfer bins and 24,001 impulse points. Use a compact JSON manifest with project identity, version, revision, rates, sweep names and indices, frame counts, channel names, settings, warnings, analysis version, roles, timing, source and result counts. The benchmark uses predictable array names and a subset of project metadata.

Run each operation in a fresh Python process on local storage. These runs used Python 3.15.3 on arm64 macOS 15.8.5 with APFS. Alternate format order between runs. Leave the filesystem cache warm.

1. Preload packed arrays for writes. Time with `perf_counter_ns` starting before manifest serialization. Use `zipfile` with stored entries or SQLite 3.55.0 with 4 KiB pages, `journal_mode=DELETE` and `synchronous=FULL`. In ZIP, write the manifest first and each array as a separate entry. In SQLite, insert the manifest as one blob and each named array as a separate blob in a second table. Commit both tables together. For both first saves, close, sync the sibling file with `fsync` and call `os.replace`.
2. Open read-only, parse the manifest and load all arrays into memory. Include open and close in the time. ZIP checks entry CRCs. SQLite reads all array rows without a separate integrity scan.
3. Rename the first sweep and advance the revision. Repeat the ZIP save or update only the SQLite manifest row in one transaction, including connection setup, commit and close.
4. Record `getrusage(RUSAGE_SELF).ru_maxrss` before verification. Outside the timed operations, compare metadata and every array byte against the fixtures after open and after the edit.

These measurements cover storage with packed buffers. They exclude capture, analysis, Rust object conversion, directory sync and UI work. SQLite connection costs matter for small files. The first single-input SQLite open took 306 ms. The next two took about 54 ms each. Measure again in the application before budgeting memory or latency, especially for cold reads, slower media and projects above 553 MiB.

## Interruption and compatibility checks

Both formats reopened with identical metadata and arrays after copying a closed two-sweep, two-input file alone. The following process kills used local files. They do not simulate power loss or verify replacement semantics on other platforms.

- Killed the ZIP writer with `SIGKILL` after six of ten arrays in the sibling file. The original stayed byte-identical and a copy opened at revision 1. In a separate 12-sweep experiment, appending a new manifest in place with Python's ZIP append mode overwrote the old directory. Killing the writer after syncing the new entry but before closing left an unreadable archive.
- Killed the SQLite writer after changing the manifest and zeroing the array blobs in one uncommitted transaction to force dirty pages to disk. Copying only the database exposed revision 2 with nine of ten arrays changed. Opening the original with its [rollback journal](https://www.sqlite.org/howtocorrupt.html#deleting_a_hot_journal) restored revision 1 and every original byte of the arrays. The integrity check passed. Staging a complete database would also protect the original but would give up the in-place update measured here.
- For each format, tried a synthetic version 0 with `sample_rate` in place of `rate`. Renaming the field in memory and advancing the version reproduced the current metadata with identical arrays. The reader rejected synthetic version 2 before loading arrays. Both source files remained byte-identical. These fixtures exercise version handling. Version 1 is the first planned release.
