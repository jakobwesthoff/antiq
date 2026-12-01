---
title: "Decide whether and how to read a single file out of a stored version"
kind: investigation
component: lib
status: needs-discussion
origin: idea
tags: [ux, architecture]
---
# Decide whether and how to read a single file out of a stored version

Raised on 2026-11-19. There is no quick way today to get at one file of an
archived piece. `grep` finds the path in the listings, but getting the file
means `fork`ing the whole version and picking the file out of the copy. A
command such as `antiq cat` or `antiq show` (or another name, see below)
could print one file of a given piece and version on stdout, or extract it
to a path. Before building it, settle whether the store format allows this
at an acceptable cost, or whether it has to change.

## Context

- A version is one `.tar.zst`: a tar stream written in-process (ADR 0050)
  and compressed as a whole with zstd at level 19, long-distance matching
  and a 128 MiB window (ADR 0051). Neither tar nor that zstd stream has an
  index, so reaching a member means decompressing everything before it. For
  a file near the end of an archive of several GB, `cat` costs about as
  much as `fork`, minus the writing.
- The listing (ADR 0053, "Listing format" in `docs/specs/spec-v1.md`)
  already holds every path with its type, mode, mtime and size. It holds no
  offset into the tar stream.
- The archive checksum covers the whole `.tar.zst`. Reading part of an
  archive cannot check it, so a damaged version would be read unverified.

## Options

1. **Stream until the member.** Decompress from the start and stop after
   the member. No format change, works for every existing version, cost
   grows with the member's position. Probably fine for small pieces and the
   right first step either way.
2. **Change the format for random access.** For example zstd's seekable
   format (independent frames plus a seek table) together with member
   offsets in the listing. Every frame starts with an empty window, so the
   ratio the 128 MiB window buys (ADR 0051, `docs/research/compression-bench.md`)
   shrinks with the frame size. Needs a new listing format version, and old
   versions keep the old format, so option 1 stays as the fallback.
3. **Cache.** Keep an extracted version (or the files read from it) in a
   cache after the first access, so reading several files of one version,
   or the same file again, decompresses once.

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

What was missing:

- A way to extract a subset (`*.md`, or one path such as `README.md`) to a
  directory outside the collection, verified against the checksum. Reading
  one file at a time with `tar -xOf` would have needed one decompression per
  file.
- `antiq grep 'README.md$' --archived --json` would have listed the
  entry points of the three pieces, but the agent did not think of it. A
  hint in `find`'s output, or a skill passage pointing from "read files of
  a version" to `grep`, would have helped.
- `find` ranked unrelated pieces next to the relevant ones and gave no score
  to tell them apart.

For this case option 1 is plenty fast. The archives are small, so the cost
is in the steps around the read, not the decompression. This supports a
command that takes several paths or a glob and writes into a directory,
which several of the open questions below lean towards.

## Open questions

- Is option 1 fast enough on the real archives to make the format question
  moot? Measure on the largest versions before deciding anything.
- How large a frame keeps the compression loss acceptable, if option 2
  comes up again?
- If a cache is used: where does it live (`.antiq/tmp/` or a per-user
  cache directory), how large may it grow, and when is it dropped?
- How does a partial read deal with the archive checksum: read unverified
  with a warning, verify the whole archive first, or offer both?
- Name: `cat` and `show` are recognisable; ADR 0023 asks for names that fit
  antiq while staying recognisable.
- Is it one command with a stdout mode and an extract mode, or two? Data on
  stdout follows ADR 0020; extraction to a path follows the destination
  rules of `unearth` and `fork`.
- How a file is named: `<piece> <path>` with `--version`, as `fork` takes
  it, or one `<piece>/<path>` argument as `grep` prints it.
- Several files or a directory at once, or exactly one file?
