# 79. Copy chosen files of a version out with extract

Date: 2026-12-01

## Status

Accepted

Amends [20. Print data to stdout, messages to stderr and offer --json on every command](0020-print-data-to-stdout-messages-to-stderr-and-offer-json-on-every-command.md)

Amends [23. Name the commands to fit the name while staying recognizable](0023-name-the-commands-to-fit-the-name-while-staying-recognizable.md)

Amends [46. Offer --dry-run on every state-changing command](0046-offer-dry-run-on-every-state-changing-command.md)

## Context

There was no command that hands out some files of a version and leaves
the version and the collection as they are. `unearth` deletes the version.
`fork` writes the whole tree below the collection root, where it is a live
piece. The agent skill told agents to unpack the archive by hand with
`zstd` and `tar`, which checks nothing against the listing.

## Decision

`extract` copies chosen files of one version into a new directory, or one
file to stdout. The version stays.

- **Selection.** `antiq extract <piece> [<glob>...] [--version <version>]
  [--from-literal <file>] [--null] [--escaped] (--to <dir> | --stdout)`.
  The piece and the version are named as for `fork`. Each glob is a
  gitignore line anchored at the piece's top, as the `ignore` lines of the
  config are. `--from-literal` reads literal paths below the piece, one per
  line, or NUL-separated with `--null`, from a file or from stdin for `-`.
  A path can hold characters that a glob reads as patterns. The paths are
  read as written, the way a person writes a path by hand. `--escaped`
  reads them in the escaped form of the JSON output instead, so the paths
  `grep --json` finds can be passed on as they are.
- **Against the listing.** The selection is resolved against the
  listing before the archive is read. A glob or literal path that selects
  nothing is a warning. A run that selects nothing fails and creates
  nothing. A version without a listing that reads is refused, as `unearth`
  refuses it.
- **Links.** A selected symlink is skipped with a warning that names its
  target. A selected hard link brings the file it links to along, with a
  warning naming that file, and both are extracted as stored.
- **Into a directory.** `--to` names a directory that must not exist and
  lies outside the collection; inside it, `fork` makes the copy. Each file
  lands at its path below the piece, so files with the same name in
  different folders do not collide, and the directories on the way come
  along. The comparison with the selected part of the listing, the stored
  modes and times and the move into place are those of `fork`. The
  staging is a folder next to the destination instead of one in
  `.antiq/tmp/`, so the rename stays on one volume. The extraction code of
  `unearth` and `fork` takes its staging folder as a parameter for this.
  No `.antiq-restored` is written.
- **To stdout.** `--stdout` writes exactly one file. The file is hashed
  while it is written and compared with its line in the listing; a
  mismatch is an error after the bytes went out.
- **Reading.** The archive is decompressed twice: once for the checks of
  the records that `fork` makes first, then once to extract, which stops
  after the last selected member.

`--json` is refused with `--stdout`, as the file's bytes take stdout. ADR
20 stays in force for every other command and for `--to`.

`extract` takes no `--dry-run`. ADR 46 stays in force for the commands it
names.

## Consequences

Both modes are locked runs with the repairs at their start, so neither
runs while another run holds the lock.

A crash before the rename leaves the staging folder next to the
destination, where the repairs do not look.

On stdout a damaged file has gone out before the run fails.
