// SPDX-License-Identifier: AGPL-3.0-or-later
//! Build-time freshness gate for the embedded web client.
//!
//! `smutje-server` embeds `bins/client/dist` with `rust-embed`, so the server
//! cannot ship without a bundle. This script fails the build when that bundle
//! is missing or older than any input `trunk build --release` consumes.
//!
//! This is std-only on purpose: a build script that needed `walkdir` would add
//! a build dependency just to recurse a handful of directories.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The exact command that refreshes the bundle.
const REBUILD: &str = "cd bins/client && trunk build --release";

fn main() {
    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("cargo always sets CARGO_MANIFEST_DIR"),
    );
    // Canonicalize so the watch paths contain no `..`; cargo tracks a directory
    // watch more reliably when the path is already normalized.
    let root = manifest_dir
        .join("../..")
        .canonicalize()
        .expect("the workspace root is reachable from bins/server");

    // `smutje-client`'s path dependencies. A new path dependency in
    // `bins/client/Cargo.toml` must be added here too, or its edits will not
    // fail the freshness gate.
    let sources = [
        root.join("bins/client/src"),
        root.join("bins/client/index.html"),
        root.join("bins/client/Trunk.toml"),
        root.join("bins/client/Cargo.toml"),
        root.join("crates/protocol"),
        root.join("crates/editor"),
        root.join("crates/terminal"),
        root.join("Cargo.lock"),
    ];
    let dist = root.join("bins/client/dist");
    let index = dist.join("index.html");

    // Register the inputs first: if the gate panics, cargo still knows what to
    // watch so the next build re-runs it.
    for source in &sources {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    println!("cargo:rerun-if-changed={}", dist.display());
    println!("cargo:rerun-if-changed=build.rs");

    let bundle_modified = match fs::metadata(&index).and_then(|metadata| metadata.modified()) {
        Ok(modified) => modified,
        Err(_) => panic!(
            "the embedded web client bundle is missing: {}\n\
             rebuild it with `{REBUILD}`.\n\
             The bundle is embedded into smutje-server at compile time, so the server cannot \
             ship without it.",
            index.display()
        ),
    };

    let mut newest: Option<(PathBuf, SystemTime)> = None;
    for source in &sources {
        collect_newest(source, &mut newest);
    }

    if let Some((path, modified)) = newest
        && modified > bundle_modified
    {
        panic!(
            "the embedded web client bundle is stale: {} is newer than {}\n\
             newest source input: {} (mtime {})\n\
             bundle:              {} (mtime {})\n\
             rebuild it with `{REBUILD}`.",
            path.display(),
            index.display(),
            path.display(),
            seconds(modified),
            index.display(),
            seconds(bundle_modified),
        );
    }
}

/// Tracks the newest modification time under `path`, recursing into directories.
///
/// Every file is also registered with cargo individually: watching only the
/// directory relies on cargo's recursive scan, and a file edit must always
/// re-run the gate.
fn collect_newest(path: &Path, newest: &mut Option<(PathBuf, SystemTime)>) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    if metadata.is_dir() {
        let Ok(entries) = fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            collect_newest(&entry.path(), newest);
        }
    } else if let Ok(modified) = metadata.modified() {
        println!("cargo:rerun-if-changed={}", path.display());
        let is_newer = newest
            .as_ref()
            .is_none_or(|(_, current)| modified > *current);
        if is_newer {
            *newest = Some((path.to_path_buf(), modified));
        }
    }
}

/// Renders a modification time as seconds since the Unix epoch.
fn seconds(time: SystemTime) -> String {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(elapsed) => format!("{}s since the epoch", elapsed.as_secs()),
        Err(_) => format!("{time:?}"),
    }
}
