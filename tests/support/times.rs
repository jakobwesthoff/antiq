// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Setting the modification time of a fixture. The tests and the unit tests
//! share this file through `#[path]`.

use std::fs::{FileTimes, set_times, set_times_nofollow};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The time `seconds` after the epoch; a negative number is before it.
pub fn unix_time(seconds: i64) -> SystemTime {
    let offset = Duration::from_secs(seconds.unsigned_abs());
    if seconds < 0 {
        UNIX_EPOCH - offset
    } else {
        UNIX_EPOCH + offset
    }
}

/// Sets the modification time of `path` to `seconds` after the epoch,
/// following a symlink. The access time stays as it is.
pub fn set_mtime(path: impl AsRef<Path>, seconds: i64) -> io::Result<()> {
    set_times(path, FileTimes::new().set_modified(unix_time(seconds)))
}

/// Sets the modification time of the symlink `path` itself.
pub fn set_symlink_mtime(path: impl AsRef<Path>, seconds: i64) -> io::Result<()> {
    set_times_nofollow(path, FileTimes::new().set_modified(unix_time(seconds)))
}
