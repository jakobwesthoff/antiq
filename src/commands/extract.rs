// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `extract` operation: copies chosen files of a version into a new
//! folder outside the collection, or one of them to stdout. The version
//! stays as it is.

use crate::archive::PackError;
use crate::archive::extract::read_member;
use crate::clock::Clock;
use crate::code_span::CodeSpan;
use crate::collection::Collection;
use crate::commands::restore::{
    Brought, Chosen, RealHooks, RestoreError, Skipped, Source, Staging, Target,
    choose_sound_version, stage_and_place,
};
use crate::commands::unearth::complete_stamps;
use crate::error::{ErrorKind, HasKind};
use crate::filesystem::tree::TreeRoot;
use crate::listing::{ListingEntry, ListingType};
use crate::plan::serialize_repairs;
use crate::progress::{Observer, Outcome as Progress, Silent, Tracker};
use crate::reference::SearchWord;
use crate::relpath::RelPath;
use crate::repair::Repair;
use crate::report::{CommandReport, Warning, setting_notes};
use crate::rules;
use crate::run::{self, RunError, Started};
use crate::shown::Shown;
use crate::versions::damage::Places;
use crate::versions::stamp::Stamp;
use ignore::gitignore::Gitignore;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

/// Why extract failed.
#[derive(Debug, thiserror::Error, miette::Diagnostic)]
pub enum ExtractError {
    #[error("{0}")]
    Run(
        #[from]
        #[diagnostic_source]
        RunError,
    ),
    #[error("{0}")]
    Restore(
        #[from]
        #[diagnostic_source]
        RestoreError,
    ),
    #[error("{0}")]
    Usage(String),
    #[error("cannot read the list of paths {path}: {source}")]
    Literal { path: String, source: io::Error },
    #[error("nothing in version {stamp} of {piece} matches what was given")]
    NothingSelected { piece: String, stamp: String },
    #[error("`--stdout` needs exactly one file, and {count} files are selected")]
    NotOneFile { count: usize },
    #[error("cannot extract to {}: {problem}", Shown(path))]
    Destination {
        path: PathBuf,
        problem: DestinationProblem,
    },
    #[diagnostic(
        code(antiq::extract::inside_collection),
        help("`fork --name <new path>` makes a copy inside the collection.")
    )]
    #[error("cannot extract to {}: it lies inside the collection", Shown(path))]
    InsideCollection { path: PathBuf },
    #[error("cannot {action} {}: {source}", Shown(path))]
    Io {
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    #[error("cannot read the archive: {0}")]
    Pack(
        #[from]
        #[diagnostic_source]
        PackError,
    ),
    #[error("{} as written differs from the listing: {what}", CodeSpan(path))]
    Differs { path: String, what: String },
}

impl HasKind for ExtractError {
    fn kind(&self) -> ErrorKind {
        match self {
            ExtractError::Run(error) => error.kind(),
            ExtractError::Restore(error) => error.kind(),
            ExtractError::Usage(_) => ErrorKind::Usage,
            _ => ErrorKind::Other,
        }
    }
}

/// Why the folder `--to` names is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DestinationProblem {
    Taken,
    /// The nearest existing path above it is no folder.
    BelowAFile {
        at: PathBuf,
    },
}

impl std::fmt::Display for DestinationProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DestinationProblem::Taken => f.write_str("it is taken"),
            DestinationProblem::BelowAFile { at } => {
                write!(f, "{} is not a folder", Shown(at))
            }
        }
    }
}

/// Where the selection goes.
#[derive(Debug, Clone)]
pub enum Mode {
    /// A new folder outside the collection; relative to the start directory
    /// when relative.
    To(OsString),
    Stdout,
}

/// What to extract.
#[derive(Debug, Clone)]
pub struct ExtractRequest {
    pub cwd: PathBuf,
    pub piece: OsString,
    pub version: Option<String>,
    pub globs: Vec<String>,
    pub literals: Option<Literals>,
    pub mode: Mode,
}

/// The list of literal paths `--from-literal` gives.
#[derive(Debug, Clone)]
pub struct Literals {
    /// The text of the list, already read.
    pub text: Vec<u8>,
    /// The paths are separated by NUL instead of newlines.
    pub null: bool,
    /// The paths are in the escaped form of the JSON output, as `grep
    /// --json` prints them, instead of the bytes of the path.
    pub escaped: bool,
}

/// One file `--to` wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenFile {
    /// Below the destination.
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// Why no folder came about although nothing is wrong with the version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkippedNote {
    pub reason: &'static str,
    pub needed: Option<u64>,
    pub available: u64,
}

/// What `extract --to` did.
#[derive(Debug, Serialize)]
pub struct ExtractReport {
    pub extracted: bool,
    pub piece: String,
    pub stamp: String,
    pub version: Timestamp,
    /// The destination, absolute.
    pub path: String,
    pub bytes: u64,
    pub files: Vec<WrittenFile>,
    #[serde(serialize_with = "serialize_repairs")]
    pub repairs: Vec<Repair>,
    pub warnings: Vec<Warning>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<SkippedNote>,
    /// Set when the folder is in place but not known to be durable.
    #[serde(skip)]
    pub unfinished: bool,
    /// The complete versions of the piece, which tell the local labels of
    /// the console apart.
    #[serde(skip)]
    pub siblings: Vec<Stamp>,
}

impl CommandReport for ExtractReport {
    fn partial(&self) -> bool {
        self.skipped.is_some() || self.unfinished
    }

    fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

/// What `extract --stdout` did besides writing the file.
#[derive(Debug)]
pub struct StdoutReport {
    pub repairs: Vec<Repair>,
    pub warnings: Vec<Warning>,
}

// =========================================================
// The selection
// =========================================================

/// The entries of a listing that a run extracts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Selection {
    /// The selected files and hard links, in listing order.
    chosen: Vec<ListingEntry>,
    warnings: Vec<Warning>,
}

/// What selects entries of the listing: the globs and the literal paths,
/// both below the piece.
struct Patterns {
    globs: Vec<(String, Gitignore)>,
    literals: Vec<(String, Option<RelPath>)>,
}

impl Patterns {
    /// Compiles the globs, each on its own so that a glob that selects
    /// nothing can be named, and splits the literal list.
    fn new(globs: &[String], literals: Option<&Literals>) -> Result<Self, ExtractError> {
        let mut compiled = Vec::new();
        for glob in globs {
            let matcher = rules::compile(std::iter::once(glob.as_str())).map_err(|error| {
                ExtractError::Usage(format!("`{}` is not a valid glob: {error}", Shown(glob)))
            })?;
            compiled.push((glob.clone(), matcher));
        }
        let literals = match literals {
            None => Vec::new(),
            Some(list) => {
                let separator = if list.null { b'\0' } else { b'\n' };
                list.text
                    .split(|byte| *byte == separator)
                    .filter(|line| !line.is_empty())
                    .map(|line| literal(line, list.escaped))
                    .collect()
            }
        };
        Ok(Patterns {
            globs: compiled,
            literals,
        })
    }

    fn is_empty(&self) -> bool {
        self.globs.is_empty() && self.literals.is_empty()
    }
}

/// One line of the literal list: the text a warning names it by, and the
/// path it gives, if it is one. A line that is no path selects nothing.
fn literal(line: &[u8], escaped: bool) -> (String, Option<RelPath>) {
    if escaped {
        let text = String::from_utf8_lossy(line).into_owned();
        match RelPath::parse(&text) {
            Ok(path) if !path.is_root() => (path.to_string(), Some(path)),
            _ => (Shown(line).to_string(), None),
        }
    } else {
        let path = RelPath::from_bytes(line.to_vec())
            .ok()
            .filter(|path| !path.is_root());
        (Shown(line).to_string(), path)
    }
}

fn as_path(path: &RelPath) -> &Path {
    Path::new(OsStr::from_bytes(path.as_bytes()))
}

/// Whether `path` is `literal` or lies below it.
fn at_or_below(path: &RelPath, literal: &RelPath) -> bool {
    let (path, literal) = (path.as_bytes(), literal.as_bytes());
    path == literal || (path.starts_with(literal) && path.get(literal.len()) == Some(&b'/'))
}

/// The target of the symlink at `path` as the warning names it: as a path
/// below the piece where it points inside, else as stored.
fn symlink_target(path: &RelPath, target: &[u8]) -> String {
    if target.starts_with(b"/") {
        return Shown(target).to_string();
    }
    let mut names: Vec<&[u8]> = path.components().collect();
    names.pop();
    for name in target.split(|byte| *byte == b'/') {
        match name {
            b"" | b"." => {}
            b".." => {
                if names.pop().is_none() {
                    return Shown(target).to_string();
                }
            }
            other => names.push(other),
        }
    }
    match RelPath::from_bytes(names.join(&b'/')) {
        Ok(inside) if !inside.is_root() => inside.to_string(),
        _ => Shown(target).to_string(),
    }
}

/// Picks the files and hard links of `entries` that `patterns` select, the
/// whole version when there are none. A symlink is skipped with a warning;
/// each glob or literal path that selects nothing is a warning.
fn select(entries: &[ListingEntry], patterns: &Patterns, version: &str, piece: &str) -> Selection {
    let mut warnings = Vec::new();
    let mut hit = vec![false; patterns.globs.len() + patterns.literals.len()];
    let mut chosen = Vec::new();
    for entry in entries {
        if entry.kind == ListingType::Dir {
            continue;
        }
        let mut selected = patterns.is_empty();
        for (index, (_, matcher)) in patterns.globs.iter().enumerate() {
            if matcher
                .matched_path_or_any_parents(as_path(&entry.path), false)
                .is_ignore()
            {
                hit[index] = true;
                selected = true;
            }
        }
        for (index, (_, literal)) in patterns.literals.iter().enumerate() {
            if literal
                .as_ref()
                .is_some_and(|literal| at_or_below(&entry.path, literal))
            {
                hit[patterns.globs.len() + index] = true;
                selected = true;
            }
        }
        if !selected {
            continue;
        }
        if entry.kind == ListingType::Symlink {
            let target = entry
                .link
                .as_ref()
                .map(|link| link.as_bytes())
                .unwrap_or_default();
            warnings.push(Warning::new(format!(
                "`{}` is a symlink to `{}` and is not extracted",
                entry.path,
                symlink_target(&entry.path, target)
            )));
            continue;
        }
        chosen.push(entry.clone());
    }
    // A literal already carries the text it is shown by; a glob is shown
    // here, like every name from the user.
    let given = patterns
        .globs
        .iter()
        .map(|(text, _)| Shown(text).to_string())
        .chain(patterns.literals.iter().map(|(text, _)| text.clone()));
    let mut misses = Vec::new();
    for (text, found) in given.zip(&hit) {
        if !found {
            misses.push(Warning::new(format!(
                "`{text}` selects nothing in version {version} of {piece}"
            )));
        }
    }
    misses.extend(warnings);
    Selection {
        chosen,
        warnings: misses,
    }
}

/// Adds the file each selected hard link names, where it is not selected
/// already, with a warning for each, as the link is extracted as a link.
fn with_link_targets(selection: &mut Selection, entries: &[ListingEntry]) {
    let mut selected: BTreeSet<RelPath> = selection
        .chosen
        .iter()
        .map(|entry| entry.path.clone())
        .collect();
    let mut added = Vec::new();
    for entry in &selection.chosen {
        if entry.kind != ListingType::Hardlink {
            continue;
        }
        let Some(target) = entry
            .link
            .as_ref()
            .and_then(|link| RelPath::from_bytes(link.as_bytes().to_vec()).ok())
        else {
            continue;
        };
        if selected.insert(target.clone()) {
            selection.warnings.push(Warning::new(format!(
                "`{}` is a hard link to `{target}`, which is extracted with it",
                entry.path
            )));
            added.push(target);
        }
    }
    if added.is_empty() {
        return;
    }
    selection.chosen = entries
        .iter()
        .filter(|entry| entry.kind != ListingType::Dir && selected.contains(&entry.path))
        .cloned()
        .collect();
}

/// The chosen entries with the directory entries above them, in listing
/// order: what the extraction writes and the comparison expects.
fn with_directories(chosen: &[ListingEntry], entries: &[ListingEntry]) -> Vec<ListingEntry> {
    let mut wanted: BTreeSet<RelPath> = BTreeSet::new();
    for entry in chosen {
        let names: Vec<&[u8]> = entry.path.components().collect();
        for taken in 1..names.len() {
            wanted.insert(
                RelPath::from_bytes(names[..taken].join(&b'/'))
                    .expect("a prefix of a valid path is a valid path"),
            );
        }
        wanted.insert(entry.path.clone());
    }
    entries
        .iter()
        .filter(|entry| wanted.contains(&entry.path))
        .cloned()
        .collect()
}

// =========================================================
// The run
// =========================================================

/// Copies the selection of a version into a new folder outside the
/// collection.
pub fn extract_to(
    collection: &Collection,
    request: &ExtractRequest,
    clock: &dyn Clock,
    zone: &TimeZone,
    observer: Option<&dyn Observer>,
) -> Result<ExtractReport, ExtractError> {
    let Mode::To(to) = &request.mode else {
        panic!("extract_to runs for `--to` only");
    };
    if to.is_empty() {
        return Err(ExtractError::Usage(
            "the folder of `--to` is empty".to_string(),
        ));
    }
    let patterns = Patterns::new(&request.globs, request.literals.as_ref())?;
    let guard = start(collection, clock)?;
    let (places, chosen) = choose(collection, request, zone)?;
    let places = places.places();
    let piece = chosen.piece.to_string();
    let stamp = chosen.stamp.to_string();

    let mut selection = select(&chosen.listing.entries, &patterns, &stamp, &piece);
    with_link_targets(&mut selection, &chosen.listing.entries);
    if selection.chosen.is_empty() {
        return Err(ExtractError::NothingSelected { piece, stamp });
    }
    let only = with_directories(&selection.chosen, &chosen.listing.entries);

    let destination = absolute(&request.cwd, Path::new(to));
    let missing = check_destination(collection, &destination)?;
    let mut warnings = setting_notes(collection);
    warnings.extend(guard.warnings().iter().cloned());
    warnings.extend(selection.warnings);

    let siblings = complete_stamps(&places, &chosen.piece);
    let mut report = ExtractReport {
        extracted: false,
        piece: piece.clone(),
        stamp: stamp.clone(),
        version: chosen.stamp.time(),
        path: Shown(&destination).to_string(),
        bytes: crate::archive::verify::content_bytes(&only),
        files: written_files(&selection.chosen, &chosen.listing.entries),
        repairs: guard.repaired().to_vec(),
        warnings: Vec::new(),
        skipped: None,
        unfinished: false,
        siblings: siblings.clone(),
    };

    let tracker = Tracker::new(observer.unwrap_or(&Silent), &piece);
    let sibling_texts: Vec<String> = siblings.iter().map(Stamp::to_string).collect();
    tracker.started(Some(report.bytes), Some(&stamp), &sibling_texts);

    let created = create_missing(&missing)?;
    let brought = place(&places, &chosen, &only, &destination, &tracker, clock);
    let brought = match brought {
        Ok(brought) => brought,
        Err(error) => {
            remove_created(&created);
            return Err(error);
        }
    };
    match brought {
        Brought::Skipped {
            reason: Skipped::NoSpace { needed, available },
            warnings: more,
        } => {
            remove_created(&created);
            report.skipped = Some(SkippedNote {
                reason: "no_space",
                needed,
                available,
            });
            warnings.extend(more.into_iter().map(Warning::new));
            tracker.finished(report.bytes, &Progress::NoRoom { needed, available });
        }
        Brought::Done {
            warnings: more,
            failure,
            ..
        } => {
            report.extracted = true;
            warnings.extend(more.into_iter().map(Warning::new));
            let mut outcome = Progress::Files(report.files.len() as u64);
            if let Some(error) = failure {
                report.unfinished = true;
                let warning = Warning::marked(
                    &report.path,
                    format!(" is in place, but it could not be made durable: {error}"),
                );
                outcome = Progress::Unfinished(warning.message.clone());
                warnings.push(warning);
            }
            tracker.finished(report.bytes, &outcome);
        }
    }
    report.warnings = warnings;
    Ok(report)
}

/// Writes the one selected file of a version to `out`.
pub fn extract_to_stdout(
    collection: &Collection,
    request: &ExtractRequest,
    clock: &dyn Clock,
    zone: &TimeZone,
    out: &mut dyn Write,
) -> Result<StdoutReport, ExtractError> {
    let patterns = Patterns::new(&request.globs, request.literals.as_ref())?;
    let guard = start(collection, clock)?;
    let (places, chosen) = choose(collection, request, zone)?;
    let places = places.places();
    let piece = chosen.piece.to_string();
    let stamp = chosen.stamp.to_string();

    let selection = select(&chosen.listing.entries, &patterns, &stamp, &piece);
    let entry = match &selection.chosen[..] {
        [] => return Err(ExtractError::NothingSelected { piece, stamp }),
        [entry] => entry,
        more => return Err(ExtractError::NotOneFile { count: more.len() }),
    };
    // A hard link has no content of its own; the file it names carries it.
    let (member, expected) = match entry.kind {
        ListingType::Hardlink => {
            let target = entry
                .link
                .as_ref()
                .and_then(|link| RelPath::from_bytes(link.as_bytes().to_vec()).ok())
                .expect("a listing that reads names a path as a hard link's target");
            let file = chosen
                .listing
                .entries
                .iter()
                .find(|candidate| candidate.path == target)
                .expect("a listing that reads holds the target of each hard link");
            (target, file)
        }
        _ => (entry.path.clone(), entry),
    };

    let mut warnings = setting_notes(collection);
    warnings.extend(guard.warnings().iter().cloned());
    warnings.extend(selection.warnings);

    let archive = archive_path(&places, &chosen);
    let read = read_member(&archive, &member, out)?;
    out.flush().map_err(|source| ExtractError::Io {
        action: "write",
        path: PathBuf::from("stdout"),
        source,
    })?;
    if read.size != expected.size {
        return Err(ExtractError::Differs {
            path: entry.path.to_string(),
            what: format!("{} bytes, the listing has {}", read.size, expected.size),
        });
    }
    if Some(&read.sha256) != expected.sha256.as_ref() {
        return Err(ExtractError::Differs {
            path: entry.path.to_string(),
            what: "its SHA-256 differs".to_string(),
        });
    }
    Ok(StdoutReport {
        repairs: guard.repaired().to_vec(),
        warnings,
    })
}

/// Takes the lock and runs the repairs, as every locked run starts.
fn start(collection: &Collection, clock: &dyn Clock) -> Result<run::RunGuard, ExtractError> {
    match run::start(collection, clock, false)? {
        Started::Guarded(guard) => Ok(guard),
        Started::DryRun { .. } => unreachable!("a run that is no dry run is guarded"),
    }
}

/// The folders of the store that a choice reads.
struct StorePlaces {
    pieces_dir: PathBuf,
    tmp_pack_dir: PathBuf,
}

impl StorePlaces {
    fn places(&self) -> Places<'_> {
        Places {
            pieces_dir: &self.pieces_dir,
            tmp_pack_dir: &self.tmp_pack_dir,
        }
    }
}

/// The sound version the request names. A search word that matches one
/// piece is acted on, as `extract` removes nothing.
fn choose(
    collection: &Collection,
    request: &ExtractRequest,
    zone: &TimeZone,
) -> Result<(StorePlaces, Chosen), ExtractError> {
    let store = StorePlaces {
        pieces_dir: collection.pieces_dir(),
        tmp_pack_dir: collection.tmp_dir().join("pack"),
    };
    let chosen = choose_sound_version(
        collection,
        &store.places(),
        &request.cwd,
        &request.piece,
        request.version.as_deref(),
        zone,
        SearchWord::Acts,
    )?;
    Ok((store, chosen))
}

fn archive_path(places: &Places, chosen: &Chosen) -> PathBuf {
    let name = chosen
        .version
        .archives
        .first()
        .expect("a sound version has an archive");
    places
        .pieces_dir
        .join(OsStr::from_bytes(chosen.piece.as_bytes()))
        .join(name)
}

/// The files of the report: the chosen files and hard links, a hard link
/// with the size of the file it names.
fn written_files(chosen: &[ListingEntry], entries: &[ListingEntry]) -> Vec<WrittenFile> {
    let sizes: HashMap<&RelPath, u64> = entries
        .iter()
        .filter(|entry| entry.kind == ListingType::File)
        .map(|entry| (&entry.path, entry.size))
        .collect();
    chosen
        .iter()
        .map(|entry| {
            let size = match (&entry.kind, &entry.link) {
                (ListingType::Hardlink, Some(link)) => {
                    RelPath::from_bytes(link.as_bytes().to_vec())
                        .ok()
                        .and_then(|target| sizes.get(&target).copied())
                        .unwrap_or(0)
                }
                _ => entry.size,
            };
            WrittenFile {
                path: entry.path.to_string(),
                size,
                sha256: entry.sha256.clone().unwrap_or_default(),
            }
        })
        .collect()
}

// =========================================================
// The destination
// =========================================================

/// `given` made absolute against `cwd`, with `.` and `..` resolved from the
/// text, as a piece reference is.
fn absolute(cwd: &Path, given: &Path) -> PathBuf {
    let mut path = PathBuf::new();
    for component in cwd.join(given).components() {
        match component {
            Component::ParentDir => {
                path.pop();
            }
            Component::CurDir => {}
            other => path.push(other),
        }
    }
    path
}

/// Refuses a destination that exists, lies below something that is not a
/// folder, or lies inside the collection. Returns the folders above it that
/// do not exist yet, shallowest first. Symlinks above it are followed, as
/// `/tmp` is one on macOS.
fn check_destination(
    collection: &Collection,
    destination: &Path,
) -> Result<Vec<PathBuf>, ExtractError> {
    let refuse = |problem| ExtractError::Destination {
        path: destination.to_path_buf(),
        problem,
    };
    let look = |path: &Path| match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(source) => Err(ExtractError::Io {
            action: "look at",
            path: path.to_path_buf(),
            source,
        }),
    };
    if look(destination)? {
        return Err(refuse(DestinationProblem::Taken));
    }
    let mut missing = Vec::new();
    let mut nearest = destination
        .parent()
        .expect("an absolute path below the root has a parent")
        .to_path_buf();
    while !look(&nearest)? {
        missing.push(nearest.clone());
        nearest = nearest
            .parent()
            .expect("the root of the file system exists")
            .to_path_buf();
    }
    missing.reverse();
    let resolved = std::fs::canonicalize(&nearest).map_err(|source| ExtractError::Io {
        action: "resolve",
        path: nearest.clone(),
        source,
    })?;
    if !resolved.is_dir() {
        return Err(refuse(DestinationProblem::BelowAFile { at: nearest }));
    }
    let rest = destination
        .strip_prefix(&nearest)
        .expect("the nearest existing folder lies above the destination");
    let root = std::fs::canonicalize(collection.root())
        .unwrap_or_else(|_| collection.root().to_path_buf());
    if resolved.join(rest).starts_with(&root) {
        return Err(ExtractError::InsideCollection {
            path: destination.to_path_buf(),
        });
    }
    Ok(missing)
}

/// Creates the folders above the destination, shallowest first, and
/// returns the ones it made.
fn create_missing(missing: &[PathBuf]) -> Result<Vec<PathBuf>, ExtractError> {
    let mut created = Vec::new();
    for folder in missing {
        if let Err(source) = std::fs::create_dir(folder) {
            remove_created(&created);
            return Err(ExtractError::Io {
                action: "create",
                path: folder.clone(),
                source,
            });
        }
        created.push(folder.clone());
    }
    Ok(created)
}

/// Removes the folders this run made above the destination, deepest
/// first; one that is not empty stays.
fn remove_created(created: &[PathBuf]) {
    for folder in created.iter().rev() {
        let _ = std::fs::remove_dir(folder);
    }
}

/// The staging area in the destination's parent: `.antiq-extract-<n>` with
/// the first number that names nothing there yet.
fn area_name(parent: &Path) -> String {
    (1_u64..)
        .map(|number| format!(".antiq-extract-{number}"))
        .find(|name| std::fs::symlink_metadata(parent.join(name)).is_err())
        .expect("a u64 counter does not run out")
}

/// Stages the selection next to `destination` and renames it into place.
fn place(
    places: &Places,
    chosen: &Chosen,
    only: &[ListingEntry],
    destination: &Path,
    tracker: &Tracker,
    clock: &dyn Clock,
) -> Result<Brought, ExtractError> {
    let parent = destination
        .parent()
        .expect("an absolute path below the root has a parent");
    let name = destination
        .file_name()
        .expect("a path resolved from its text ends in a name");
    let root = TreeRoot::open(parent).map_err(|source| ExtractError::Io {
        action: "open",
        path: parent.to_path_buf(),
        source,
    })?;
    let area = area_name(parent);
    let staging = Staging {
        root: &root,
        area: RelPath::parse(&area).expect("the area's name is a valid path"),
        area_path: parent.join(&area),
        space_path: parent.to_path_buf(),
    };
    let target = RelPath::from_bytes(name.as_bytes().to_vec()).map_err(|error| {
        ExtractError::Usage(format!("`{}` is not a path: {error}", Shown(destination)))
    })?;
    let source = Source {
        piece: &chosen.piece,
        version: &chosen.version,
        listing: Some(&chosen.listing),
        compare: true,
        only: Some(only),
    };
    Ok(stage_and_place(
        places,
        &source,
        &target,
        &Target::Outside,
        tracker,
        &staging,
        clock.now(),
        &RealHooks,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::LinkTarget;

    fn entry(path: &str, kind: ListingType) -> ListingEntry {
        ListingEntry {
            path: RelPath::parse(path).expect("a valid path"),
            kind,
            size: if kind == ListingType::File { 3 } else { 0 },
            mtime: 0,
            mode: 0o644,
            link: None,
            sha256: matches!(kind, ListingType::File | ListingType::Hardlink)
                .then(|| "ab".repeat(32)),
        }
    }

    fn linked(path: &str, kind: ListingType, target: &str) -> ListingEntry {
        ListingEntry {
            link: Some(LinkTarget::from_bytes(target.as_bytes().to_vec())),
            ..entry(path, kind)
        }
    }

    /// A listing in the order a listing has: by path bytes.
    fn listing() -> Vec<ListingEntry> {
        vec![
            entry("README.md", ListingType::File),
            entry("docs", ListingType::Dir),
            entry("docs/a.md", ListingType::File),
            entry("docs/b.txt", ListingType::File),
            linked("docs/latest", ListingType::Symlink, "a.md"),
            linked("docs/same.md", ListingType::Hardlink, "docs/a.md"),
            entry("src", ListingType::Dir),
            entry("src/docs", ListingType::Dir),
            entry("src/docs/c.md", ListingType::File),
            entry("src/main.rs", ListingType::File),
        ]
    }

    fn chosen(globs: &[&str], literals: &str, null: bool) -> (Vec<String>, Vec<String>) {
        chosen_from(globs, literals, null, false)
    }

    fn chosen_from(
        globs: &[&str],
        literals: &str,
        null: bool,
        escaped: bool,
    ) -> (Vec<String>, Vec<String>) {
        let globs: Vec<String> = globs.iter().map(ToString::to_string).collect();
        let list = Literals {
            text: literals.as_bytes().to_vec(),
            null,
            escaped,
        };
        let patterns = Patterns::new(&globs, Some(&list)).expect("compiles");
        let selection = select(&listing(), &patterns, "V", "P");
        (
            selection
                .chosen
                .iter()
                .map(|entry| entry.path.to_string())
                .collect(),
            selection
                .warnings
                .iter()
                .map(|warning| warning.message.clone())
                .collect(),
        )
    }

    #[test]
    fn a_glob_without_a_slash_matches_at_any_depth() {
        let (paths, _) = chosen(&["*.md"], "", false);
        assert_eq!(
            paths,
            ["README.md", "docs/a.md", "docs/same.md", "src/docs/c.md"]
        );
    }

    #[test]
    fn a_glob_with_a_slash_is_anchored_at_the_top() {
        let (paths, _) = chosen(&["docs/*.md"], "", false);
        assert_eq!(paths, ["docs/a.md", "docs/same.md"]);
        let (paths, _) = chosen(&["/docs/"], "", false);
        assert_eq!(paths, ["docs/a.md", "docs/b.txt", "docs/same.md"]);
    }

    #[test]
    fn a_folder_glob_without_a_leading_slash_takes_every_folder_of_that_name() {
        let (paths, _) = chosen(&["docs/"], "", false);
        assert_eq!(
            paths,
            ["docs/a.md", "docs/b.txt", "docs/same.md", "src/docs/c.md"]
        );
    }

    #[test]
    fn a_literal_path_selects_itself_or_what_lies_below_it() {
        let (paths, _) = chosen(&[], "src/main.rs\nsrc/docs\n", false);
        assert_eq!(paths, ["src/docs/c.md", "src/main.rs"]);
    }

    #[test]
    fn a_literal_path_is_taken_as_its_bytes() {
        let mut entries = listing();
        // The fixture spells paths in the escaped form.
        entries.push(entry("notes/50%25.md", ListingType::File));
        let list = Literals {
            text: b"notes/50%.md".to_vec(),
            null: false,
            escaped: false,
        };
        let patterns = Patterns::new(&[], Some(&list)).expect("compiles");
        let selection = select(&entries, &patterns, "V", "P");
        assert_eq!(selection.chosen.len(), 1);
        assert!(selection.warnings.is_empty(), "{:?}", selection.warnings);
    }

    #[test]
    fn with_escaped_a_literal_path_is_read_in_the_escaped_form_of_json() {
        let mut entries = listing();
        // The fixture spells paths in the escaped form.
        entries.push(entry("notes/50%25.md", ListingType::File));
        for (text, found) in [("notes/50%25.md", true), ("notes/50%.md", false)] {
            let list = Literals {
                text: text.as_bytes().to_vec(),
                null: false,
                escaped: true,
            };
            let patterns = Patterns::new(&[], Some(&list)).expect("compiles");
            let selection = select(&entries, &patterns, "V", "P");
            assert_eq!(selection.chosen.len() == 1, found, "{text}");
        }
        let (_, warnings) = chosen_from(&[], "none%25.md", false, true);
        assert_eq!(warnings, ["`none%25.md` selects nothing in version V of P"]);
    }

    #[test]
    fn a_literal_path_is_no_glob() {
        let (paths, warnings) = chosen(&[], "*.md", false);
        assert!(paths.is_empty());
        assert_eq!(warnings, ["`*.md` selects nothing in version V of P"]);
    }

    #[test]
    fn literal_paths_split_at_nul_with_null() {
        let (paths, _) = chosen(&[], "README.md\0src/main.rs\0", true);
        assert_eq!(paths, ["README.md", "src/main.rs"]);
    }

    #[test]
    fn nothing_given_selects_the_whole_version_without_symlinks() {
        let (paths, warnings) = chosen(&[], "", false);
        assert_eq!(paths.len(), 6);
        assert!(!paths.contains(&"docs/latest".to_string()));
        assert_eq!(
            warnings,
            ["`docs/latest` is a symlink to `docs/a.md` and is not extracted"]
        );
    }

    #[test]
    fn each_pattern_that_selects_nothing_is_named() {
        let (paths, warnings) = chosen(&["*.rs", "*.pdf"], "none.txt\n", false);
        assert_eq!(paths, ["src/main.rs"]);
        assert_eq!(
            warnings,
            [
                "`*.pdf` selects nothing in version V of P",
                "`none.txt` selects nothing in version V of P"
            ]
        );
    }

    #[test]
    fn a_symlink_target_outside_the_piece_is_named_as_stored() {
        assert_eq!(
            symlink_target(&RelPath::parse("a/l").unwrap(), b"../../x"),
            "../../x"
        );
        assert_eq!(
            symlink_target(&RelPath::parse("a/l").unwrap(), b"/etc/x"),
            "/etc/x"
        );
        assert_eq!(
            symlink_target(&RelPath::parse("a/l").unwrap(), b"../b/c"),
            "b/c"
        );
    }

    #[test]
    fn a_hard_link_brings_its_target_along_with_a_warning() {
        let globs = vec!["same.md".to_string()];
        let patterns = Patterns::new(&globs, None).expect("compiles");
        let mut selection = select(&listing(), &patterns, "V", "P");
        with_link_targets(&mut selection, &listing());
        let paths: Vec<String> = selection
            .chosen
            .iter()
            .map(|entry| entry.path.to_string())
            .collect();
        assert_eq!(paths, ["docs/a.md", "docs/same.md"]);
        assert_eq!(
            selection
                .warnings
                .last()
                .map(|warning| warning.message.as_str()),
            Some("`docs/same.md` is a hard link to `docs/a.md`, which is extracted with it")
        );
    }

    #[test]
    fn the_directories_above_the_chosen_files_come_along() {
        let chosen: Vec<ListingEntry> = listing()
            .into_iter()
            .filter(|entry| entry.path.to_string() == "src/docs/c.md")
            .collect();
        let paths: Vec<String> = with_directories(&chosen, &listing())
            .iter()
            .map(|entry| entry.path.to_string())
            .collect();
        assert_eq!(paths, ["src", "src/docs", "src/docs/c.md"]);
    }

    #[test]
    fn an_invalid_glob_is_a_usage_error() {
        let error = Patterns::new(&["bad\\".to_string()], None)
            .err()
            .expect("the glob is refused");
        assert_eq!(error.kind(), ErrorKind::Usage);
    }

    #[test]
    fn a_relative_destination_is_resolved_from_its_text() {
        assert_eq!(
            absolute(Path::new("/work/a"), Path::new("../notes/./x")),
            PathBuf::from("/work/notes/x")
        );
        assert_eq!(
            absolute(Path::new("/work"), Path::new("/tmp/x")),
            PathBuf::from("/tmp/x")
        );
    }
}
