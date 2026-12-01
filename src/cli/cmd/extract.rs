// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `extract` command: copies chosen files of a version out of the
//! collection, or one of them to stdout.

use super::progress::{self, Restored};
use super::unearth::{description, label};
use crate::cli::console::cards::Summary;
use crate::cli::notice::{self, Notice};
use crate::cli::output::{Output, Style};
use crate::cli::table::decimal_size;
use crate::cli::{Context, ExtractArgs};
use antiq::clock::SystemClock;
use antiq::collection::Collection;
use antiq::commands::extract::{
    ExtractError, ExtractReport, ExtractRequest, Literals, Mode, extract_to, extract_to_stdout,
};
use antiq::report::CommandReport;
use antiq::shown::{Shown, escape_controls};
use antiq::versions::naming::system_zone;
use anyhow::Context as _;
use jiff::tz::TimeZone;
use std::io::{self, Read, Write};

pub fn run(ctx: &Context, args: &ExtractArgs, out: &mut Output) -> anyhow::Result<u8> {
    // The bytes of the file take stdout, so no JSON object can go there.
    if args.stdout && ctx.json {
        return Err(antiq::Error::from(ExtractError::Usage(
            "`--json` cannot be used with `--stdout`, which writes the file's bytes to stdout"
                .to_string(),
        )))
        .context("extract the files");
    }
    let literals = match &args.from_literal {
        None => None,
        Some(path) => Some(Literals {
            text: read_literals(&ctx.start, path).context("read the list of paths")?,
            null: args.null,
            escaped: args.escaped,
        }),
    };
    let collection = Collection::find(&ctx.start)
        .map_err(antiq::Error::from)
        .context("find the antiq collection")?;
    let request = ExtractRequest {
        cwd: ctx.start.clone(),
        piece: args.piece.clone(),
        version: args.version.clone(),
        globs: args.globs.clone(),
        literals,
        mode: match &args.to {
            Some(to) => Mode::To(to.clone()),
            None => Mode::Stdout,
        },
    };
    let zone = system_zone();
    match &request.mode {
        Mode::Stdout => to_stdout(&collection, &request, &zone, out),
        Mode::To(_) => to_folder(ctx, &collection, &request, &zone, out),
    }
}

/// The text of `--from-literal`: the file it names, or stdin for `-`. A
/// relative path starts at the directory the run starts in.
fn read_literals(start: &std::path::Path, path: &std::path::Path) -> anyhow::Result<Vec<u8>> {
    let failed = |source| {
        antiq::Error::from(ExtractError::Literal {
            path: Shown(path).to_string(),
            source,
        })
    };
    if path == std::path::Path::new("-") {
        let mut text = Vec::new();
        io::stdin().read_to_end(&mut text).map_err(failed)?;
        return Ok(text);
    }
    Ok(std::fs::read(start.join(path)).map_err(failed)?)
}

/// Hands the bytes of the file to stdout as they come.
struct RawStdout<'a>(&'a mut Output);

impl Write for RawStdout<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.stdout_raw(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn to_stdout(
    collection: &Collection,
    request: &ExtractRequest,
    zone: &TimeZone,
    out: &mut Output,
) -> anyhow::Result<u8> {
    let report = extract_to_stdout(collection, request, &SystemClock, zone, &mut RawStdout(out))
        .map_err(antiq::Error::from)
        .context("extract the file")?;
    let mut notices: Vec<Notice> = report
        .repairs
        .iter()
        .map(|repair| Notice::Note(format!("repaired: {}", repair.describe())))
        .collect();
    notices.extend(notice::warnings(&report.warnings));
    out.notices(&notices).context("print the notes")?;
    Ok(0)
}

fn to_folder(
    ctx: &Context,
    collection: &Collection,
    request: &ExtractRequest,
    zone: &TimeZone,
    out: &mut Output,
) -> anyhow::Result<u8> {
    let style = out.stdout_style();
    // On a terminal the piece shows as a card while the files are copied,
    // as for a fork, and its line replaces the line of the pipe.
    let (result, shown) = progress::watch(
        ctx,
        out,
        false,
        description(style, zone),
        |observer| extract_to(collection, request, &SystemClock, zone, Some(observer)),
        || extract_to(collection, request, &SystemClock, zone, None),
        |_| Vec::new(),
    )?;
    let report = result
        .map_err(antiq::Error::from)
        .context("extract the files")?;

    if ctx.json {
        out.json(Some("extract"), &report)
            .context("print the result")?;
    } else {
        let lines = done_lines(&report, style, zone);
        if let Some(shown) = &shown {
            let summary = done_summary(&report, &ctx.start, shown.took());
            shown.print_summary(out, &summary)?;
        } else {
            for line in &lines.stdout {
                out.line(line).context("print the result")?;
            }
        }
        out.notices(&lines.notices).context("print the notes")?;
        if shown.is_none() {
            for line in &lines.stderr {
                out.note(line).context("print the notes")?;
            }
        }
    }
    Ok(if report.partial() { 3 } else { 0 })
}

/// The last line of a run that showed cards: where the files went, or that
/// the version was skipped.
fn done_summary(
    report: &ExtractReport,
    cwd: &std::path::Path,
    took: std::time::Duration,
) -> Summary {
    let verb = format!("Extracted {} files", report.files.len());
    progress::restore_summary(
        &Restored {
            verb: &verb,
            piece: &report.piece,
            path: &report.path,
            skipped: report.skipped.is_some(),
            unfinished: report.unfinished,
        },
        // The destination is absolute, so no root goes in front of it.
        std::path::Path::new("/"),
        cwd,
        took,
    )
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Lines {
    stdout: Vec<String>,
    /// Warnings and repairs, written before the lines of `stderr`.
    notices: Vec<Notice>,
    stderr: Vec<String>,
}

fn done_lines(report: &ExtractReport, style: Style, zone: &TimeZone) -> Lines {
    let piece = escape_controls(&report.piece);
    let mut lines = Lines::default();
    for repair in &report.repairs {
        lines
            .notices
            .push(Notice::Note(format!("repaired: {}", repair.describe())));
    }
    lines.notices.extend(notice::warnings(&report.warnings));
    if let Some(skipped) = &report.skipped {
        lines.stderr.push(match skipped.needed {
            Some(needed) => format!(
                "Skipped {piece}: {} needed, {} free",
                decimal_size(needed),
                decimal_size(skipped.available)
            ),
            None => format!(
                "Skipped {piece}: out of space during the extraction, {} free",
                decimal_size(skipped.available)
            ),
        });
    } else {
        lines.stdout.push(format!(
            "Extracted {} files of {piece} (version {}) to {}",
            report.files.len(),
            label(&report.stamp, &report.siblings, style, zone),
            escape_controls(&report.path)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::console::cards::Tone;
    use antiq::commands::extract::{SkippedNote, WrittenFile};
    use jiff::Timestamp;

    const PIPE: Style = Style {
        width: 80,
        color: false,
        terminal: false,
        utf8: true,
    };

    fn report(skipped: Option<SkippedNote>) -> ExtractReport {
        ExtractReport {
            extracted: skipped.is_none(),
            piece: "projects/scanner".to_string(),
            stamp: "2026-11-04T090211".to_string(),
            version: Timestamp::UNIX_EPOCH,
            path: "/work/notes".to_string(),
            bytes: 3,
            files: vec![WrittenFile {
                path: "README.md".to_string(),
                size: 3,
                sha256: "ab".repeat(32),
            }],
            repairs: Vec::new(),
            warnings: Vec::new(),
            skipped,
            unfinished: false,
            siblings: Vec::new(),
        }
    }

    #[test]
    fn a_pipe_names_the_count_the_piece_the_version_and_the_folder() {
        let lines = done_lines(&report(None), PIPE, &TimeZone::UTC);
        assert_eq!(
            lines.stdout,
            ["Extracted 1 files of projects/scanner (version 2026-11-04T090211) to /work/notes"]
        );
    }

    #[test]
    fn the_summary_names_the_folder_from_the_start_directory() {
        let summary = done_summary(
            &report(None),
            std::path::Path::new("/work"),
            std::time::Duration::from_secs(1),
        );
        assert_eq!(
            (summary.tone, summary.parts[0].0.clone()),
            (Tone::Ok, "Extracted 1 files to ./notes".to_string())
        );
    }

    #[test]
    fn a_skipped_run_is_told_on_stderr_by_its_piece() {
        let lines = done_lines(
            &report(Some(SkippedNote {
                reason: "no_space",
                needed: Some(9_000),
                available: 3_000,
            })),
            PIPE,
            &TimeZone::UTC,
        );
        assert!(lines.stdout.is_empty());
        assert_eq!(
            lines.stderr,
            ["Skipped projects/scanner: 9.0 kB needed, 3.0 kB free"]
        );
    }
}
