---
title: "Add an extract command that copies files out of a stored version"
kind: feature
component: lib
origin: idea
tags: [ux]
---
# Add an extract command that copies files out of a stored version

Raised on 2026-11-19 and decided on 2026-12-01. There is no way today to
get at some files of an archived piece without changing the collection:
`unearth` deletes the version, and `fork` writes the whole tree below the
collection root, where it becomes a new live piece. People and agents fall
back to unpacking the archive by hand (the agent skill even tells them to,
`skills/antiq/SKILL.md`, "To read a file of a version"), without any
checksum. `antiq extract` copies chosen files of one version into a new
directory, or one file to stdout, checks them against the listing and
leaves the version as it is.

## Decisions

All taken by the user on 2026-12-01, over six rounds; ADR 0078 and ADR
0079 and the `extract` section of `docs/specs/spec-v1.md` record them. Where a later round
replaced an earlier answer, only the result is listed.

- No change to the store format (no zstd seekable frames, no member
  offsets in the listing) and no cache. The archive is read from its
  start.
- Reuse the existing code and generalize it where needed; no new code for
  behaviour that only sounds nice. A choice that blocks reuse or adds much
  code goes back to the user first.
- Two modes. Into a directory: the selected members, written in one
  extraction. To stdout: exactly one file.
- Synopsis: `antiq extract <piece> [<glob>...] [--version <stamp>]
  [--from-literal <file>] [--null] (--to <dir> | --stdout)`. `<piece>` and
  `--version` as for `fork`; one `<piece>/<path>` argument was rejected, as
  piece paths hold slashes too.
- Globs are matched against the path below the piece; a directory path
  takes everything below it. `--from-literal <file>` (`-` for stdin) reads
  literal paths, one per line, or NUL-separated with `--null`. The intended
  use is `grep` to find the paths, then `extract` with that list.
- The selection is resolved against the listing before anything is
  decompressed. Each pattern or literal path that selects nothing is a
  warning naming it; when nothing at all is selected, the run fails with
  exit 1 and creates nothing.
- A selected symlink is skipped with a warning that names its target, as a
  path inside the archive where it points there. A selected hard link
  brings its target file along, both extracted as stored and linked, with
  a warning naming the target.
- Each file lands at its path below the piece inside the destination
  (`docs/a.md` goes to `<dir>/docs/a.md`), as `fork` writes the contents
  into its destination; the directories on the way come along. Files and
  directories get their stored mode and modification time, as `fork`
  sets them. The archive's top folder is not written.
- The destination must not exist; antiq creates it. One version per run.
- Verifying and moving into place work as for `unearth` and `fork`:
  compare the tree with the selected part of the listing
  (`compare_with_listing`), rename into place. The staging is a folder
  `.antiq-extract-<n>` in the destination's parent instead of one in
  `.antiq/tmp/`, so the rename stays on one volume: `place` and
  `bring_back_to` in `src/commands/restore.rs` get the staging folder as a
  parameter. Fork's same-volume refusal does not apply.
- `--to` must lie outside the collection; inside it is refused, naming
  `fork --name`.
- Without any glob or literal path the whole version is selected.
- Both modes are locked runs with the repairs at their start, `--stdout`
  included.
- The package is decompressed twice: the existing `scan` pass, which also
  checks the zstd checksum of the whole archive, then one extraction pass
  that stops after the last selected member.
- The stdout mode hashes the member with `HashingReader` while it writes
  it out and compares with its SHA-256 line in the listing. A mismatch is
  an error on stderr with exit 1, after the bytes went out, as `zstd -dc`
  does with a bad frame.
- A version without a usable listing is refused, naming `fork` and
  `rebuild`, as `unearth` refuses it (`choose_version`). A version of a
  newer format and one with two files in a slot are refused too.
- `--json` in the directory mode prints piece, version and each written
  path with size and SHA-256. The stdout mode refuses `--json` as a usage
  error, which amends ADR 0020 for that mode.
- No `-n`.
- The name is `extract` (ADR 0023). `uncover` was rejected as a
  near-synonym of `unearth`, the command that deletes the version; `take`
  sounds as if the version were gone afterwards; `cat` fits a stdout-only
  command.

## Findings

- Measured on 2026-12-01 on an M4 Pro, `zstd -dc --long=27` over the
  largest of the 347 versions of a real collection: 3.46 GB uncompressed
  (19 091 files, ratio 1.2) in 1.44 s, 3.15 GB (1.1) in 0.90 s, 1.31 GB
  (5.8) in 0.34 s, 1.18 GB (10) in 0.36 s. The files were probably in the
  page cache; a cold read adds the read time of the compressed bytes. A
  seekable format would give up compression ratio (every frame starts
  with an empty window, ADR 0051) to save at most that much.
- The archive checksum covers the whole `.tar.zst`, so a partial read
  cannot use it. The listing's checksum line per file (see "Listing
  format" in `docs/specs/spec-v1.md`) checks exactly the bytes handed
  out, and the listing carries its own zstd content checksum.
- Reuse map, read in the code on 2026-12-01: `choose_version` and
  `check_destination_names` in `src/commands/restore.rs`,
  `TargetRules::probe` in `src/archive/names.rs`, `scan` and `Extraction`
  in `src/archive/extract.rs` (the extraction needs a filter so unselected
  members are checked but not written), `compare_with_listing` in
  `src/archive/verify.rs`, which takes any slice of the listing, and the
  `glob` crate as for piece patterns. `scan` exists because the `tar`
  crate reads every long-name and pax record whole into memory; it refuses
  records above 64 KiB in raw mode first.

## Observed use (2026-12-01)

An agent session working in a folder outside the collection needed the
notes of three earlier pieces that antiq had archived, to repeat a task
done there before. The user allowed unearthing them.

What it needed: the Markdown files of each piece, about 25 files across the
three. Not the data files or scripts beside them, and not the folders back
in the collection.

What it did:

1. `antiq find <word> --archived --json` returned about 50 versions. Two
   were wanted; the rest were unrelated fuzzy matches. The third piece does
   not contain the word in its name, so it was missing. The agent fell back
   to `ls .antiq/pieces | rg -i '<several words>'`.
2. `ls` on each piece folder to get the archive file names, although `find
   --json` already gives the stamp the name is built from.
3. Unpacked each whole archive by hand outside the collection, into the
   session's scratch directory: `zstd -dc <archive> | tar -x`, as the agent
   skill describes for reading a version. The archives are a few tens of
   MB compressed, a few seconds each. No checksum was checked.

It ran neither `unearth` nor `fork`. `unearth` deletes the version, which
nothing called for. `fork` writes a working copy below the collection root.
That copy is a new live piece and goes idle again later, while the agent
only wanted a throwaway copy elsewhere.

`antiq grep 'README.md$' --archived --json` would have listed the entry
points of the three pieces, but the agent did not think of it. The
ranking of `find` is a separate matter with a todo of its own.

## Done when

- The command works as the `extract` section of `docs/specs/spec-v1.md`
  describes, reusing the code named in the reuse map.
- The agent skill's passage on reading a file of a version and the hint
  under "I need X again" point to `grep` and `extract` instead of `zstd |
  tar`, and the README lists the command.
- `tests/extract.rs` covers both modes, the checks and the refusals; a
  scenario covers `grep` followed by `extract` with a literal list.
