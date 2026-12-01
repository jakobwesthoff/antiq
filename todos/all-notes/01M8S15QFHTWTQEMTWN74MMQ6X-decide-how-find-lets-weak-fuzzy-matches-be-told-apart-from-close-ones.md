---
title: "Decide how find lets weak fuzzy matches be told apart from close ones"
kind: investigation
component: lib
status: needs-discussion
origin: discussion
tags: [ux]
---
# Decide how find lets weak fuzzy matches be told apart from close ones

Found on 2026-12-01 in an agent session that looked for archived pieces.
`antiq find <word> --archived --json` returned about 50 versions, of which
two were wanted; the rest were unrelated pieces that matched the word with
letters spread over their paths. Nothing in the output told the agent which
rows matched closely, so it fell back to `ls .antiq/pieces | rg`.

## Context

- ADR 0076 orders the pieces by the fuzzy matcher's score, best first, and
  decides that "the output carries no mark or separator for the ranking".
  `find --json` carries no score field (checked in the code on
  2026-12-01).
- Its Consequences name a known weakness: a match inside a word or at a
  camelCase boundary can score below a scattered match (`tools/oldScan` 89
  against `clients/scala-notes` 103 for `scan`).
- A file that the user remembers is found with `grep`, not `find`; that
  part of the session is covered by the extract command and the agent
  skill.

## Options

1. Add the score to every row of `find --json`, leaving the text output
   as it is. An agent can then cut off weak matches itself. Amends ADR
   0076.
2. Mark or separate weak matches in both outputs, by a threshold relative
   to the best score.
3. Leave out matches below such a threshold, with a flag to show all.

## Open questions

- Is a score from the fuzzy matcher stable enough to put into JSON, or
  does it tie the output to the matcher crate's version?
- What threshold, if any, separates a close match from a weak one?

## Relations

- Relates to: [Add an extract command that copies files out of a stored version](01M7SX4FP0TY9PTHYCT1E9MSSV-add-an-extract-command-that-copies-files-out-of-a-stored-version.md), the same observed agent session
