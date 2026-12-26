// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Embeds the short Git commit hash as the build identifier, so a stale module in the game
//! folder is easy to spot in the console and in crash reports.

use std::process::Command;

/// Fails the build if a commit in the history has a `Claude-Session` trailer. Does nothing
/// without one, or where there is no git history to read.
fn reject_session_trailers() {
    let Ok(log) = Command::new("git")
        .args(["log", "--format=%h", "--grep=^Claude-Session:"])
        .output()
    else {
        return;
    };
    let found = String::from_utf8_lossy(&log.stdout);
    let found: Vec<&str> = found.split_whitespace().collect();
    assert!(
        found.is_empty(),
        "commits with a Claude-Session trailer, remove it from their messages: {}",
        found.join(" ")
    );
}

fn main() {
    reject_session_trailers();
    let from_git = Command::new("git")
        .args(["rev-parse", "--short=10", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let from_env = std::env::var("GITHUB_SHA")
        .ok()
        .and_then(|s| s.get(..10).map(str::to_owned));
    let build = from_git
        .or(from_env)
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=GMODSHADE_BUILD={build}");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs/heads");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
}
