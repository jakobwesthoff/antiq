// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `antiq extract` seen from outside the binary, on stores the scenario
//! harness writes by hand.

use crate::support::cmd::snapshot;
use crate::support::scenario::collection::{Clock, Collection, CollectionBuilder};
use crate::support::scenario::world::{Mode, Setup, World};
use std::fs;
use std::path::{Path, PathBuf};

const NEW: &str = "2026-11-04T090211";
const OLD: &str = "2026-09-03T121500";

fn world(mode: Mode, build: impl FnOnce(&mut CollectionBuilder)) -> World {
    let clock = Clock::now();
    let mut builder = Collection::build(&clock);
    builder.patterns(&["projects/*"]);
    build(&mut builder);
    World::new(Setup::new(builder.finish()), mode)
}

fn notes(builder: &mut CollectionBuilder) {
    builder
        .version("projects/notes", OLD, &[("README.md", "old\n")])
        .version(
            "projects/notes",
            NEW,
            &[
                ("README.md", "readme\n"),
                ("docs/a.md", "alpha\n"),
                ("docs/b.txt", "beta\n"),
                ("docs/a[1].md", "bracket\n"),
                ("src/main.rs", "fn main() {}\n"),
            ],
        );
}

/// A folder outside the collection that the test owns.
struct Outside {
    dir: tempfile::TempDir,
}

impl Outside {
    fn new() -> Outside {
        Outside {
            dir: tempfile::tempdir().expect("a temp dir"),
        }
    }

    fn path(&self, rest: &str) -> PathBuf {
        self.dir.path().join(rest)
    }

    fn text(&self, rest: &str) -> String {
        self.path(rest).to_str().expect("UTF-8").to_string()
    }
}

/// The relative paths of the files below `root`, sorted.
fn files_below(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for item in fs::read_dir(&dir).expect("the folder lists") {
            let path = item.expect("an entry").path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rest = path.strip_prefix(root).expect("below the root");
                found.push(rest.to_str().expect("UTF-8").to_string());
            }
        }
    }
    found.sort();
    found
}

fn store_names(world: &World) -> Vec<String> {
    let mut names: Vec<String> =
        fs::read_dir(world.collection().path(".antiq/pieces/projects/notes"))
            .expect("the store folder")
            .map(|item| {
                item.expect("item")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
    names.sort();
    names
}

#[test]
fn globs_copy_the_files_they_select_out_of_the_collection() {
    for mode in [Mode::Text, Mode::Json] {
        let world = world(mode, notes);
        let outside = Outside::new();
        let store = store_names(&world);
        let to = outside.text("out");
        let run = world.run(&["extract", "projects/notes", "*.md", "--to", &to]);
        run.expect_code(0)
            .keys(&[
                "format",
                "command",
                "extracted",
                "piece",
                "stamp",
                "version",
                "path",
                "bytes",
                "files",
                "repairs",
                "warnings",
            ])
            .text_only(|out| {
                assert_eq!(
                    out,
                    format!("Extracted 3 files of projects/notes (version {NEW}) to {to}\n")
                );
            })
            .json_only(|json| {
                assert_eq!(json["command"], "extract");
                assert_eq!(json["extracted"], true);
                assert_eq!(json["stamp"], NEW);
                assert_eq!(json["path"], to.as_str());
                assert_eq!(json["files"][0]["path"], "README.md");
                assert_eq!(json["files"][0]["size"], 7);
                assert_eq!(json["files"].as_array().map(Vec::len), Some(3));
            });
        assert_eq!(
            files_below(&outside.path("out")),
            ["README.md", "docs/a.md", "docs/a[1].md"]
        );
        assert_eq!(
            fs::read_to_string(outside.path("out/docs/a.md")).expect("reads"),
            "alpha\n"
        );
        assert_eq!(store_names(&world), store, "the version stays");
        assert!(
            !world.collection().path("projects/notes").exists(),
            "nothing goes into the collection"
        );
        let left: Vec<String> = fs::read_dir(outside.dir.path())
            .expect("lists")
            .map(|item| {
                item.expect("item")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(left, ["out"], "no staging is left next to the folder");
    }
}

#[test]
fn without_a_glob_the_whole_version_is_copied() {
    let world = world(Mode::Text, notes);
    let outside = Outside::new();
    world
        .run(&["extract", "projects/notes", "--to", &outside.text("all")])
        .expect_code(0);
    assert_eq!(files_below(&outside.path("all")).len(), 5);
}

#[test]
fn a_literal_list_takes_names_with_glob_characters_as_they_are() {
    let world = world(Mode::Text, notes);
    let outside = Outside::new();
    let list = outside.path("list.txt");
    fs::write(&list, "docs/a[1].md\nsrc\n").expect("writes");
    world
        .run(&[
            "extract",
            "projects/notes",
            "--from-literal",
            list.to_str().expect("UTF-8"),
            "--to",
            &outside.text("out"),
        ])
        .expect_code(0);
    assert_eq!(
        files_below(&outside.path("out")),
        ["docs/a[1].md", "src/main.rs"]
    );
}

#[test]
fn a_literal_list_is_read_as_written_or_with_escaped_as_json_spells_it() {
    let world = world(Mode::Text, |builder| {
        builder.version("projects/notes", NEW, &[("50%.md", "half\n")]);
    });
    for (line, flags, out) in [
        ("50%.md", &[][..], "plain"),
        ("50%25.md", &["--escaped"][..], "escaped"),
    ] {
        let outside = Outside::new();
        let list = outside.path("list.txt");
        fs::write(&list, line).expect("writes");
        let to = outside.text(out);
        let mut args = vec![
            "extract",
            "projects/notes",
            "--from-literal",
            list.to_str().expect("UTF-8"),
            "--to",
            &to,
        ];
        args.extend_from_slice(flags);
        world.run(&args).expect_code(0);
        assert_eq!(
            fs::read_to_string(outside.path(&format!("{out}/50%.md"))).expect("reads"),
            "half\n"
        );
    }
}

#[test]
fn a_search_word_that_matches_one_piece_is_acted_on() {
    let world = world(Mode::Text, notes);
    let outside = Outside::new();
    world
        .run(&[
            "extract",
            "notes",
            "README.md",
            "--to",
            &outside.text("out"),
        ])
        .expect_code(0);
    assert!(outside.path("out/README.md").is_file());
}

#[test]
fn an_older_version_is_named_by_its_stamp() {
    let world = world(Mode::Text, notes);
    let outside = Outside::new();
    world
        .run(&[
            "extract",
            "projects/notes",
            "--version",
            OLD,
            "--to",
            &outside.text("out"),
        ])
        .expect_code(0);
    assert_eq!(
        fs::read_to_string(outside.path("out/README.md")).expect("reads"),
        "old\n"
    );
}

#[test]
fn folders_above_the_destination_are_created() {
    let world = world(Mode::Text, notes);
    let outside = Outside::new();
    world
        .run(&[
            "extract",
            "projects/notes",
            "src/",
            "--to",
            &outside.text("a/b/out"),
        ])
        .expect_code(0);
    assert!(outside.path("a/b/out/src/main.rs").is_file());
}

#[test]
fn a_destination_that_exists_is_refused() {
    for mode in [Mode::Text, Mode::Json] {
        let world = world(mode, notes);
        let outside = Outside::new();
        fs::create_dir(outside.path("taken")).expect("creates");
        let run = world.run(&["extract", "projects/notes", "--to", &outside.text("taken")]);
        run.expect_code(1).json_only(|json| {
            assert_eq!(json["error"]["kind"], "other");
        });
        assert!(snapshot(&outside.path("taken")).is_empty());
    }
}

#[test]
fn a_destination_inside_the_collection_is_refused_naming_fork() {
    for mode in [Mode::Text, Mode::Json] {
        let world = world(mode, notes);
        let inside = world.collection().path("projects/copy");
        let run = world.run(&[
            "extract",
            "projects/notes",
            "--to",
            inside.to_str().expect("UTF-8"),
        ]);
        run.expect_code(1)
            .json_only(|json| {
                assert_eq!(json["error"]["kind"], "other");
                let fix = json["error"]["fix"].as_str().unwrap_or_default();
                assert!(fix.contains("fork --name"), "{json}");
            })
            .text_only(|_| {
                assert!(
                    run.stderr.contains("inside the collection"),
                    "{}",
                    run.stderr
                );
            });
        assert!(!inside.exists());
    }
}

#[test]
fn a_selection_of_nothing_fails_and_creates_nothing() {
    for mode in [Mode::Text, Mode::Json] {
        let world = world(mode, notes);
        let outside = Outside::new();
        let run = world.run(&[
            "extract",
            "projects/notes",
            "*.pdf",
            "--to",
            &outside.text("a/out"),
        ]);
        run.expect_code(1).json_only(|json| {
            assert_eq!(json["error"]["kind"], "other");
        });
        assert!(!outside.path("a").exists());
    }
}

#[test]
fn a_glob_that_selects_nothing_is_a_warning_beside_one_that_does() {
    let world = world(Mode::Text, notes);
    let outside = Outside::new();
    let run = world.run(&[
        "extract",
        "projects/notes",
        "*.rs",
        "*.pdf",
        "--to",
        &outside.text("out"),
    ]);
    run.expect_code(0);
    assert!(
        run.stderr.contains(&format!(
            "`*.pdf` selects nothing in version {NEW} of projects/notes"
        )),
        "{}",
        run.stderr
    );
}

#[test]
fn stdout_writes_the_bytes_of_one_file() {
    let world = world(Mode::Text, notes);
    let run = world.run(&["extract", "projects/notes", "docs/a.md", "--stdout"]);
    run.expect_code(0);
    assert_eq!(run.stdout, "alpha\n");
}

#[test]
fn stdout_refuses_a_selection_of_more_than_one_file() {
    let world = world(Mode::Text, notes);
    let run = world.run(&["extract", "projects/notes", "*.md", "--stdout"]);
    run.expect_code(1);
    assert_eq!(run.stdout, "");
    assert!(
        run.stderr
            .contains("needs exactly one file, and 3 files are selected"),
        "{}",
        run.stderr
    );
}

#[test]
fn stdout_with_json_is_a_usage_error() {
    let world = world(Mode::Json, notes);
    let run = world.run(&["extract", "projects/notes", "README.md", "--stdout"]);
    run.expect_code(2).json_only(|json| {
        assert_eq!(json["error"]["kind"], "usage");
    });
}

#[test]
fn neither_or_both_of_to_and_stdout_are_usage_errors() {
    let world = world(Mode::Text, notes);
    world.run(&["extract", "projects/notes"]).expect_code(2);
    world
        .run(&["extract", "projects/notes", "--stdout", "--to", "/tmp/x"])
        .expect_code(2);
    world
        .run(&["extract", "projects/notes", "--null", "--stdout"])
        .expect_code(2);
    world
        .run(&["extract", "projects/notes", "--escaped", "--stdout"])
        .expect_code(2);
}
