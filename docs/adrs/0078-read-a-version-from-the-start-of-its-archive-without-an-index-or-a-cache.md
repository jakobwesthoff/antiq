# 78. Read a version from the start of its archive without an index or a cache

Date: 2026-12-01

## Status

Accepted

## Context

Reading some files of a version needs a way to reach their members in
the archive. A version is one tar stream compressed as a single zstd
stream (ADR 0050, ADR 0051). Neither has an index, so a member is reached
only by decompressing everything before it.

## Decision

A command that reads some members of a version decompresses the archive
from its start. The store format stays as it is: no seekable zstd frames,
no member offsets in the listing. Nothing extracted is kept in a cache
between runs.

The largest version of a real collection, 3.46 GB in 19 091 files,
decompressed in 1.44 s with `zstd -dc --long=27` on an Apple M4
Pro. Seekable frames each start with an empty window, which gives up part
of the ratio the 128 MiB window of ADR 0051 buys.

## Consequences

The cost of reading a member grows with its position in the archive. A
member near the end costs a decompression of the whole archive.
