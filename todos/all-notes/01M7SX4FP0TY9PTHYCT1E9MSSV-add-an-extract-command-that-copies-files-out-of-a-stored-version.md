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
directory anywhere, or one file to stdout, checks each against the listing
and leaves the version and the collection as they are.

## Decisions

- 2026-12-01, user: stream the archive from its start up to the last
  member needed. No change to the store format (no zstd seekable frames,
  no member offsets in the listing) and no cache.
- 2026-12-01, user: write nothing beyond the output, to spare the SSD.
  Nothing is staged in `.antiq/tmp/`, also not for stdout or `--json`.
- 2026-12-01, user: two modes. Into a directory: members chosen by paths
  and globs, written in one pass. To stdout: exactly one file, selected
  with a flag like tar's `-O`.
- 2026-12-01, user: arguments are `<piece> [--version <stamp>]` as for
  `fork`, followed by paths and globs matched against the path below the
  piece. A directory path takes everything below it. One
  `<piece>/<path>` argument was rejected: piece paths hold slashes too.
- 2026-12-01, user: a literal list of paths comes from a file or stdin,
  one per line, through an option such as `--from-literal <file>` (`-`
  for stdin). A path found by `grep` may hold glob characters, and a long
  list exceeds the argument limit of the shell. The intended use is
  `grep` to find the paths, then `extract` with that list.
- 2026-12-01, user: each file lands at its path below the piece inside the
  destination (`docs/a.md` goes to `<dir>/docs/a.md`), as `fork` writes the
  contents into its destination, so equal file names in different folders
  never collide. The archive's top folder is not written.
- 2026-12-01, user: the destination must not exist; antiq creates it. One
  version per run.
- 2026-12-01, user: each member is hashed as it is read and compared with
  its SHA-256 line in the listing. On stdout the bytes go out as they
  come, and a mismatch is an error on stderr with exit 1, as `zstd -dc`
  does with a bad frame. In the directory mode each file is written under
  a temporary name in its final folder and renamed after its hash
  matches; a mismatch deletes it and fails the run.
- 2026-12-01, user: `--json` in the directory mode prints piece, version
  and each written path with size and SHA-256. The stdout mode refuses
  `--json` as a usage error, which amends ADR 0020 for that mode.
- 2026-12-01, user: no lock, as for `grep`, since the command writes
  nothing inside the collection.
- 2026-12-01, user: the name is `extract` (ADR 0023). `uncover` was
  rejected as a near-synonym of `unearth`, the command that deletes the
  version; `take` sounds as if the version were gone afterwards; `cat`
  fits a stdout-only command.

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

## Open questions

These can be settled while writing the ADR and the spec section:

- The exact option names: the stdout flag, `--to <dir>` or a positional
  destination, and the literal list (`--from-literal`), with or without
  `-0` for NUL-separated paths.
- What a selected symlink or hard link becomes in the directory mode
  (symlinks as they are, ADR 0027; a hard link to a target that is also
  selected as a link, otherwise as a copy) and on stdout (a symlink
  refused, a hard link read through its target).
- Whether a path or glob that selects nothing is an error, a warning, or
  only an error when nothing at all is selected.
- How a damaged version (no listing: read with a warning as `fork` does),
  a version of a newer format and a doubled slot (refused as for `fork`)
  are treated.
- Whether the member names are checked against the destination volume
  before writing (ADR 0054), and whether `-n` (ADR 0046) applies to a
  command that writes outside the collection only.

## Done when

- An ADR records the decisions above with their reasons, and ADR 0020 and
  ADR 0023 are amended by it.
- `docs/specs/spec-v1.md` has an `extract` section.
- The agent skill's passage on reading a file of a version and the hint
  under "I need X again" point to `grep` and `extract` instead of `zstd |
  tar`, and the README lists the command.
- `tests/extract.rs` covers both modes, the hash check and the refusals;
  a scenario covers `grep` followed by `extract` with a literal list.
