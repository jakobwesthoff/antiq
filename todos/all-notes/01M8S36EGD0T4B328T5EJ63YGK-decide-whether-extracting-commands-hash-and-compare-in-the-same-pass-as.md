---
title: "Decide whether extracting commands hash and compare in the same pass as the extraction"
kind: investigation
component: lib
status: needs-discussion
origin: discussion
tags: [architecture]
---
# Decide whether extracting commands hash and compare in the same pass as the extraction

Raised by the user on 2026-12-01 while designing `extract`. `unearth` and
`fork` extract a version into staging and then compare the staged tree
with the listing in a second step, which reads every extracted file back
to hash it (see "Verifying" in `docs/specs/spec-v1.md`). `extract` was
decided to work the same way, with only its stdout mode hashing the member
in the stream. The question is whether all of them should hash each file,
and check its type, size, mode and modification time against the listing,
while they write it, and drop the read-back.

## Context

- The extraction writes members in `Extraction::extract`
  (`src/archive/extract.rs`); the comparison is `compare_with_listing` in
  `src/archive/verify.rs`, which walks the staged tree and reads every
  file. `HashingReader` (`src/archive/hashing.rs`) already hashes the
  stream while archiving and in the strict verify.
- The read-back checks what the volume returns for the staged tree, which
  a hash of the stream does not. Whether those bytes come from the disk or
  from the page cache is open in the related todo.
- The comparison also checks things an in-stream check would need to
  cover separately: the paths and types the walk finds, the directory
  modes and times set in the final pass, and that nothing else is in the
  tree.

## Open questions

- Is the read-back worth its cost, given what it proves if it reads from
  the page cache?
- Which of the comparison's checks would remain as a cheap walk without
  reading file contents?
- Does the strict verify of `archive` (ADR 0033) fall under the same
  question, or only the commands that extract?

## Relations

- Relates to: [Check whether the read-back of an archive reaches the disk or only the page cache](01M6PXT4M04GP6TP4ZR73RS4FC-check-whether-the-read-back-of-an-archive-reaches-the-disk-or-only-the.md), what a read-back proves
- Relates to: [Add an extract command that copies files out of a stored version](01M7SX4FP0TY9PTHYCT1E9MSSV-add-an-extract-command-that-copies-files-out-of-a-stored-version.md), where the question came up
