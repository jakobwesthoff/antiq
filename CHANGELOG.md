# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.10.1] - 2026-12-01

### Fixed

- The help wraps to the width of the terminal, at most 100 columns. Long
  lines, such as those of `push --help`, used to run past the edge of a
  narrow terminal.
- The usage line of `extract --help` names the piece and the globs first,
  and the help of the globs says in full that none selects every file.

### Changed

- The dependencies are updated to their newest versions, among them jiff
  1.0 and the libzstd 1.6.0 that zstd-sys bundles.

## [1.10.0] - 2026-12-01

### Added

- `extract` copies chosen files of a version into a new folder outside
  the collection, or one file to stdout, and keeps the version. Globs are
  gitignore lines below the piece; `--from-literal` takes a list of exact
  paths, and with `--escaped` the paths as `grep --json` prints them. Every file is checked
  against the listing. The agent skill uses it in place of unpacking an
  archive by hand.
- The skill has a part `tidy-archives` (`antiq skill tidy-archives`) on how an agent keeps
  the `.antiqignore` and `.antiq-timeless` files of a piece: what each
  file does, what may go into `.antiqignore`, what never does, and how to
  check a change with a dry run.

## [1.9.0] - 2026-11-23

### Added

- `grep` searches the files of the live pieces as well as the archived
  ones. A live piece is walked with the rules an archive of it would use,
  without entering the directories they ignore, so what the `ignore` lines
  and the `.antiqignore` files leave out is not searched and a `target/`
  among them costs the walk one entry. `live` stands first among the versions of a path and of a
  piece: `src/main.rs   live and both versions`, in a pipe
  `piece  live  path`, and in `--json` as `live` on the piece and on the
  file. A problem in the walk of a piece is a warning that names the piece
  and the reason. `--live` and `--archived` restrict the search to one side,
  as for `find`.
- `find` lists the live pieces, the folders the patterns of the collection
  select, as rows of their own. Their VERSION reads `live`, their SIZE and
  FILES read `-`, and under `--json` they have `"state": "live"` and null
  for the stamp, the version and the sizes. `--live` lists only them and
  `--archived` only the versions, as `find` did before. Both together are
  a usage error.

### Changed

- On a volume that treats two spellings of a name as one, a live piece that
  shares its name with a store folder is one piece for `find` and `grep`,
  shown under the spelling of the store folder. A query or a pattern that
  matches either spelling finds it, and `--live` shows the spelling the
  folder has on disk.
- `find` without a query lists the live pieces as well as the archived
  ones, and a query ranks both together. A piece that is live and has
  versions lists its live row directly before its versions.
- `grep` without a hit says `no path matches <pattern>`, and `no archived
  path matches <pattern>` under `--archived`. The hint `antiq unearth` at
  the end of a terminal listing stays only when a stored version of a piece
  that is not live holds a hit. The help line of `grep` reads `Search the file paths of live pieces
  and archived versions`, and the README of `.antiq` has the same line.
- `find` and `grep` fail when the patterns or the exclude list of the
  collection cannot be used or its root cannot be listed, as `status` does.
  `grep` also fails when an `ignore` or `timeless` line cannot be used or
  the walk of a live piece runs out of file descriptors. `--archived` reads
  the store only and does not fail that way. A directory that selection
  cannot read is the warning `unreadable: <dir>`.
- A listing of `find` without a row says `no live pieces and no versions in the
  collection` where it said `no versions in the collection`, which stays
  the note of `find --archived`.
- The help line of `find` reads `Find and list the pieces and their
  versions`. The README that antiq keeps in `.antiq` names the live pieces
  in its `find` line, so every collection writes it again at the next run
  that takes the lock.

## [1.8.0] - 2026-11-23

### Changed

- `find` lists the pieces that match the query by the score of the match,
  best first, and by path among equal scores. Without a query it still
  lists by path. The candidates of an ambiguous search word come in the
  same order, in the table on a terminal, in the `candidate:` lines and
  in `error.candidates`.

### Fixed

- The table of the closest pieces that `unearth`, `fork`, `rebuild` and
  `forget` show after an unknown search word lists them nearest first, as
  documented, and no longer by path.

## [1.7.1] - 2026-11-20

### Fixed

- `antiq skill --install` writes the parts under `references/` first and
  `SKILL.md` last. An install that failed at a part used to leave a
  `SKILL.md` stamped with the new version over missing or old parts, so
  the warning about an older installed copy stayed silent; now the copy
  keeps the `SKILL.md` it had. The `installed` lines and the JSON
  `installed` list name `SKILL.md` last.
- On a terminal without UTF-8, the finished line of a piece of `unearth`,
  `fork`, `push` and `rebuild` whose name had to be shortened was one
  column wider than the terminal and could wrap, because the layout
  counted the mark `ok` as one column. The name gives up that column.

## [1.7.0] - 2026-11-18

### Changed

- On a terminal with colour, the explanatory text is set in italics: the
  WHAT column of `status` (dim as before), the reasons under the finished
  line of a refused, skipped (for lack of room too) or unfinished piece,
  and the right column of `grep`. The result of a piece and the marks of
  `find` and `list` are not.
- A reason why `archive` or `import` leaves a folder alone has one wording
  in every view, the one of the WHAT column of `status`. A nested
  collection reads `nested antiq collection: <dir>` and a pin reads `kept
  by .antiq-pin` on the `refused` lines of `archive`, in its dry run, in
  the reasons under the card of a refused piece, in the error of `import`
  and in the `text` of `--json`, where they read `nested collection:
  <dir>` and `pinned: <path>`. A piece without a file that counts reads
  `empty: no file counts` in `archive`, as it did in `import`, where
  `archive` said `empty: <piece>`. Several reasons of one folder are
  joined by `; `, where `archive` and `import` used `, `. The `path` of a
  reason in the JSON is unchanged.
- On a terminal, the card of a pinned piece that `archive` was told by name
  reads `kept by .antiq-pin. antiq unpin <piece> releases it`, where it
  said `pinned, so it stays as it is. antiq unpin <piece> releases it`.

## [1.6.0] - 2026-11-12

### Added

- On a terminal, the finished line of a piece that `archive` or `import`
  archived shows the size of its archive next to the size of its content,
  such as `412 MB → 96 MB`, followed by the share of the content size the
  archive kept, such as `23 %`. A long piece name or a narrow terminal drops
  the share, and a terminal narrower still drops the archive size too.
- On a terminal, the closing line of `archive` ends with the total size of
  the archives of the pieces it archived, such as `1.3 GB stored`, and the
  closing line of `import` shows the content size, the archive size and the
  share of the version, such as `(412 MB → 96 MB, 23 %)`. A line wider than
  the terminal is written without them.

## [1.5.0] - 2026-11-12

### Added

- `.antiq/README.md` tells whoever finds the folder what it is, what antiq
  is and where to get it, the main commands, how to read a version with
  `zstd`, `tar` and `shasum`, and that an AI agent runs `antiq skill`.
  `init` writes it. Every run that takes the lock writes it again when it
  is missing or differs from the text of the antiq that runs, so a
  collection made by an older antiq gets it with its first run, which
  reports `repaired: write .antiq/README.md`. A dry run lists the write
  too. antiq owns the file, so a change made by hand is replaced.

## [1.4.1] - 2026-11-12

### Fixed

- `rebuild` names the listing and the checksum file it writes by the
  bytes of the archive's file name. An archive name that is not UTF-8 no
  longer gets sidecars under a name with U+FFFD in it, and its checksum
  file names the archive, so `shasum -a 256 -c` finds it. A checksum file
  that an earlier `rebuild` wrote for such a name names a different file
  than the archive, so the version is now reported as damaged and `push`
  refuses it: delete that checksum file and run `rebuild` again, which
  checks the archive against the listing that is still there. A name with
  a line break is refused by `rebuild`, also in a dry run, instead of
  failing while the listing is written or leaving a checksum file that
  antiq reads as damaged

## [1.4.0] - 2026-11-12

### Added

- `antiq skill` prints an agent skill, a guide for AI coding agents to
  antiq's commands, their JSON output and which of them delete
  something. `antiq skill <part>` prints one of its parts (`mirroring`,
  `import`, `damage`), and `antiq skill --install <dir>` writes the skill
  to `<dir>/antiq/`, for a skills directory such as `.claude/skills`.
  `antiq skill` and `antiq --version` warn when they find an installed
  copy of the skill that is older than the antiq that runs

### Changed

- A `%` in a path or name is shown as `%25` in all text output, and a byte
  that is not UTF-8 as `%XX`, so that a shown name stands for exactly one
  name. The prose texts of `--json` carry the same form: the `message` and
  `fix` of errors and warnings, the `text` of refusal reasons, the
  `message` of skipped entries, the `damage` and `reasons` of versions and
  the notes. The structured fields (`piece`, `path`, `candidates`,
  `source`) are unchanged
- `grep` shows the piece and the path by the same rule on a terminal and in
  a pipe: a control character as `%XX` of its bytes, a `%` as `%25` and a
  byte that is not UTF-8 as `%XX`. A pipe line used to carry the raw bytes
  and a terminal the escapes of a listing (`\n`, `\t`, `\\`), so a newline
  in an archived path split a hit into two lines. The pipe and terminal
  forms now show a backslash as it is, and the match is still found in the
  raw path
- A pasteable command that names a path with a control character writes it
  in the `$'...'` quoting of a shell, as it did for a path that is not
  UTF-8, so the command names the exact path. The commands of the status
  fix, the refused push, the unpin hint of an archive card and the "did you
  mean" hint wrote a piece with a `%` as `%25`, which named another piece;
  they write the piece itself. A word that starts with `=` is quoted
- `archive -n` names, under each piece it would archive, the entries the
  version leaves out, as `import -n` does: a `Would leave out <path>` line
  for each ignored entry (a folder once, with a trailing `/`) and for
  `.antiq-restored`, and a `left_out` list in the action of `--json`.
  These entries are deleted with the folder without a copy. A real run
  prints what it printed before

### Fixed

- Error output shows a path or name with a control character, a bidi
  control or U+2028 and U+2029 in the same escaped form as the result
  lines, in the title, the text, "How to fix it", the candidates and the
  lines that rsync and other programs said, and in the usage error for an
  argument of the command line. A newline in a name could forge a line of
  an error, such as an `error:` line in a pipe
- An error message of several lines, such as the explanation of an invalid
  `config.toml`, the names a volume cannot hold or the regex error of
  `grep`, shows its first line as the title and the lines after it below.
  On a terminal they are lines under the title, in a pipe they are indented
  by two spaces under the `error:` line, and the `message` of `--json` keeps
  its line breaks. They were one line with `%0A` for each break
- A `%` or a byte that is not UTF-8 in a name shows as `%25` or `%XX` in the
  messages about damaged and doubled version files, a refused `forget`, a
  push refusal that names files to delete, the files of `rebuild` and
  `forget`, the skills directory of the outdated-skill warning, and the
  `-C` directory and typed piece of a command written to paste, which
  keep a name that is not UTF-8 by its bytes in `$'...'`
- `import -n` lists an ignored folder once when an ignored name sorts
  between the folder and its content, such as `cache.log` next to
  `cache/`. The content of the folder was listed as well
- A control character in a path, such as a newline or ESC in a file name,
  or a bidi control or the separators U+2028 and U+2029, is shown as `%`
  and the hex digits of its bytes in the `Would ...` lines of a dry run,
  in the result lines of `archive`, `import`, `push` and `init`, in notes
  and warnings, and in the fix lines of `status`, as `find` already did. A
  newline in a name could forge a line of a dry run, such as a `Would
  archive` line. `--json` carries the `message` and `fix` of errors and
  warnings in that form too; its other fields are unchanged

## [1.3.0] - 2026-11-11

### Changed

- `list` is now `find`, and its help line reads "Find and list the
  versions of pieces". `list` still works as an alias, which the help does
  not show. The `--json` envelope carries `"command": "find"` instead of
  `"command": "list"`, also for a run through `list`, so a script that
  checks for `list` has to change
- `find` marks the letters of each piece path that the query matched in
  bold red on a terminal with colour. The output without colour, in a
  pipe and with `--json` is unchanged

### Fixed

- A search word also matches a piece path that differs from it only in
  Unicode composition, such as a typed `é` against an `e` followed by a
  combining accent, and the letters it matched are marked on that path
- The closest pieces offered for an unknown search word include a path
  that differs from the word only in Unicode composition
- The tables of an ambiguous piece reference mark the letters the search
  word matched on the right letters when the piece path holds a control
  character or a decomposed accent

## [1.2.0] - 2026-11-06

### Added

- `push --take-over` rewrites the marker of the target to this machine and
  this collection path when it names this collection on another machine or
  at another path, and pushes. A marker of another collection stays
  refused

## [1.1.0] - 2026-11-06

### Added

- `import` shows a progress card on a terminal, as `archive` does. A pipe,
  `--json` and a dry run print what they printed before

## [1.0.0] - 2026-11-06

The first release of antiq: it keeps the idle folders of a collection as
`tar.zst` archives, finds them again and mirrors the collection to one
target.

### Added

- `init` makes a directory a collection, with a commented configuration
  in `.antiq/config.toml`
- `status` lists the pieces that are due, soon, pinned or refused, each
  with its reason. A piece is due when its newest file has not changed
  for 30 days (`idle_days`)
- `archive` packs every due piece, or one piece now, into a `tar.zst`
  version, reads the archive back and compares it with the folder, and
  only then removes the folder. A folder that changed in the meantime is
  skipped
- `pin` and `unpin` keep a piece from being archived with a `.antiq-pin`
  file. `collection.ignore`, `collection.timeless`, `collection.exclude`
  and the `.antiqignore` and `.antiq-timeless` files decide what is packed
  and what counts for the idle check
- `list` lists the versions, `grep` searches the paths of all archived
  files
- `unearth` brings a version back and removes it from the collection,
  `fork` extracts a working copy and keeps the version, `forget` deletes
  versions
- `import` packs a folder from elsewhere as a version
- `rebuild` repairs a damaged version whose listing or checksum file is
  missing or does not match
- `push` mirrors the live folders and the versions to a local or ssh
  target with rsync 3.2.4 or newer. `--init` claims the target, and
  `--if-reachable` lets an unattended run skip an unreachable one
- A failed `push` names a compressed log of everything rsync printed
  (`zstd -dc <path> | less` reads it) and groups similar error lines
  under the exit code's meaning. antiq keeps the last 10 logs of a
  collection and the newest one of a failed push
- Progress cards with a bar for every piece on a terminal, plain lines in
  a pipe, and one JSON object with `--json`
- `-n` / `--dry-run` on every command that changes something
- Archives and listings are readable without antiq: `tar.zst` files and
  checksum lists that `shasum -c` reads once `zstd` has decompressed them
- `antiq --version` shows Archie beside the version on an interactive
  terminal with 24-bit colour, and the plain version in a pipe
- macOS and Linux

[Unreleased]: https://github.com/jakobwesthoff/antiq/compare/v1.10.1...HEAD
[1.10.1]: https://github.com/jakobwesthoff/antiq/compare/v1.10.0...v1.10.1
[1.10.0]: https://github.com/jakobwesthoff/antiq/compare/v1.9.0...v1.10.0
[1.9.0]: https://github.com/jakobwesthoff/antiq/compare/v1.8.0...v1.9.0
[1.8.0]: https://github.com/jakobwesthoff/antiq/compare/v1.7.1...v1.8.0
[1.7.1]: https://github.com/jakobwesthoff/antiq/compare/v1.7.0...v1.7.1
[1.7.0]: https://github.com/jakobwesthoff/antiq/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/jakobwesthoff/antiq/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/jakobwesthoff/antiq/compare/v1.4.1...v1.5.0
[1.4.1]: https://github.com/jakobwesthoff/antiq/compare/v1.4.0...v1.4.1
[1.4.0]: https://github.com/jakobwesthoff/antiq/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/jakobwesthoff/antiq/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/jakobwesthoff/antiq/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/jakobwesthoff/antiq/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/jakobwesthoff/antiq/releases/tag/v1.0.0
