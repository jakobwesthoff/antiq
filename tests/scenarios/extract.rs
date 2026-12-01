// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Scenarios: the notes of an archived piece are wanted elsewhere. `grep`
//! finds their paths, `extract` copies exactly those files out of the
//! collection, and the version stays.

use super::import::no_staging_left;
use crate::support::scenario::collection::{Clock, Collection};
use crate::support::scenario::state::State;
use crate::support::scenario::world::{Mode, Setup, World, both_modes};
use crate::support::tree::Tree;
use std::fs;

const PIECE: &str = "projects/notes";
const STAMP: &str = "2026-09-03T101500";

const FILES: [(&str, &str); 4] = [
    ("README.md", "the notes\n"),
    ("log/[2026] actions.md", "what was done\n"),
    ("log/data.csv", "a,b\n"),
    ("src/sort.py", "print()\n"),
];

fn notes_world(clock: &Clock) -> Setup {
    let collection = Collection::build(clock)
        .patterns(&["*/*"])
        .version(PIECE, STAMP, &FILES)
        .version(
            "projects/other",
            "2026-01-05T101500",
            &[("README.md", "other\n")],
        )
        .finish();
    Setup::new(collection)
}

/// The paths below `PIECE` that `grep` reports, read from the pipe lines
/// (`piece`, `stamp`, `path`) or from the JSON object.
fn grepped_paths(world: &World, pattern: &str) -> Vec<String> {
    let run = world.run(&["grep", pattern, "--archived"]);
    run.expect_code(0);
    match world.mode() {
        Mode::Text => run
            .stdout
            .lines()
            .filter_map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                (fields[0] == PIECE && fields[1] == STAMP).then(|| fields[2].to_string())
            })
            .collect(),
        Mode::Json => {
            let mut paths = Vec::new();
            run.json_only(|json| {
                for piece in json["pieces"].as_array().expect("a list") {
                    if piece["piece"] != PIECE {
                        continue;
                    }
                    for file in piece["files"].as_array().expect("a list") {
                        paths.push(file["path"].as_str().expect("a path").to_string());
                    }
                }
            });
            paths
        }
    }
}

#[test]
fn the_paths_grep_finds_are_extracted_as_a_literal_list() {
    both_modes(notes_world, |world| {
        let store_before = State::raw(&world.collection().path(".antiq/pieces"));
        let scratch = Tree::new();

        let paths = grepped_paths(world, r"\.md$");
        assert_eq!(paths, ["README.md", "log/[2026] actions.md"]);
        let list = scratch.path("paths.txt");
        fs::write(&list, paths.join("\n")).expect("the list is written");

        let to = scratch.path("notes");
        let run = world.run(&[
            "extract",
            PIECE,
            "--version",
            STAMP,
            "--from-literal",
            list.to_str().expect("UTF-8"),
            "--escaped",
            "--to",
            to.to_str().expect("UTF-8"),
        ]);
        run.expect_code(0).json_only(|json| {
            let written: Vec<&str> = json["files"]
                .as_array()
                .expect("a list")
                .iter()
                .map(|file| file["path"].as_str().expect("a path"))
                .collect();
            assert_eq!(written, ["README.md", "log/[2026] actions.md"]);
        });

        for (path, content) in &FILES[..2] {
            assert_eq!(
                fs::read_to_string(to.join(path)).expect("the file is there"),
                *content,
                "{path}"
            );
        }
        assert!(!to.join("log/data.csv").exists());
        assert!(!to.join("src").exists());

        assert_eq!(
            store_before.diff(&State::raw(&world.collection().path(".antiq/pieces"))),
            None,
            "the versions stay as they were"
        );
        assert!(!world.collection().path(PIECE).exists());
        no_staging_left(world);
    });
}
