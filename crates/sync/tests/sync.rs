// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for the jj sync layer.
//!
//! Every test skips cleanly when `jj` is not installed, so the workspace test
//! suite still works on machines that only build the server crates.

use std::path::{Path, PathBuf};

use smutje_sync::{ChangeStatus, JjRepo, SyncConfig, init_bare_remote, is_available};
use tempfile::TempDir;

struct Fixture {
    dir: TempDir,
    remote: PathBuf,
    repo: JjRepo,
}

async fn require_jj() -> bool {
    if is_available(Path::new("jj")).await {
        true
    } else {
        println!("skipping sync integration test: `jj` is not available");
        false
    }
}

fn default_config() -> SyncConfig {
    SyncConfig::default()
}

async fn fixture_with_config(config: SyncConfig) -> Fixture {
    let dir = tempfile::tempdir().expect("tempdir");
    let remote = dir.path().join("remote.git");
    init_bare_remote(&remote, Path::new("git"), &config.bookmark)
        .await
        .expect("create bare remote");
    let repo = JjRepo::init_with_remote(
        dir.path().join("workspace"),
        remote.to_str().expect("remote path is UTF-8"),
        config,
    )
    .await
    .expect("initialise repository");
    Fixture { dir, remote, repo }
}

async fn fixture() -> Fixture {
    fixture_with_config(default_config()).await
}

fn remote_url(fixture: &Fixture) -> &str {
    fixture.remote.to_str().expect("remote path is UTF-8")
}

fn write(root: &Path, relative: &str, contents: impl AsRef<[u8]>) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent directory");
    }
    std::fs::write(path, contents).expect("write file");
}

#[tokio::test]
async fn init_checkpoint_and_push() {
    if !require_jj().await {
        return;
    }
    let fixture = fixture().await;
    write(fixture.repo.root(), "hello.txt", "hello\n");

    let checkpoint = fixture
        .repo
        .checkpoint("initial")
        .await
        .expect("checkpoint");

    assert!(checkpoint.pushed, "checkpoint should have been pushed");
    assert_eq!(checkpoint.change.description, "initial");
    assert!(
        checkpoint
            .change
            .bookmarks
            .iter()
            .any(|bookmark| bookmark == "main"),
        "checkpoint change should be bookmarked main: {:?}",
        checkpoint.change.bookmarks
    );
    assert!(!checkpoint.change.change_id.is_empty());
    assert!(!checkpoint.change.commit_id.is_empty());
    assert!(checkpoint.conflicts.is_empty());

    let version = fixture.repo.version().await.expect("jj version");
    assert!(!version.is_empty());
}

/// A remote whose `HEAD` is not the sync bookmark (one created by a host git
/// defaulting to `master`, before `init_bare_remote` pinned it) still clones
/// into a workspace that can push: the clone tracks `main@origin` itself.
#[tokio::test]
async fn a_clone_of_a_master_headed_remote_can_push() {
    if !require_jj().await {
        return;
    }
    let fixture = fixture().await;
    write(fixture.repo.root(), "base.txt", "base\n");
    fixture
        .repo
        .checkpoint("base")
        .await
        .expect("base checkpoint");
    std::fs::write(fixture.remote.join("HEAD"), "ref: refs/heads/master\n")
        .expect("point the remote HEAD at master");

    let second = JjRepo::clone(
        remote_url(&fixture),
        fixture.dir.path().join("second"),
        default_config(),
    )
    .await
    .expect("clone second workspace");
    write(second.root(), "second.txt", "second\n");
    let checkpoint = second
        .checkpoint("second")
        .await
        .expect("a clone of a master-headed remote pushes");
    assert!(checkpoint.pushed);
}

/// Cloning an external repository whose only branch is `master` yields a
/// local `main` at its head, so the server can seed its remote from it.
#[tokio::test]
async fn a_clone_of_a_master_only_repository_gets_the_sync_bookmark() {
    if !require_jj().await {
        return;
    }
    let dir = tempfile::tempdir().expect("tempdir");
    let upstream = dir.path().join("upstream");
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@x.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&upstream)
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?}");
    };
    std::fs::create_dir_all(&upstream).expect("upstream dir");
    git(&["init", "-q", "--initial-branch=master"]);
    write(&upstream, "README.md", "imported\n");
    git(&["add", "README.md"]);
    git(&["commit", "-qm", "initial"]);

    let clone = JjRepo::clone(
        upstream.to_str().expect("UTF-8"),
        dir.path().join("clone"),
        default_config(),
    )
    .await
    .expect("clone a master-only repository");
    // The server's import path: seed its own remote before any checkpoint.
    let server = dir.path().join("server.git");
    init_bare_remote(&server, Path::new("git"), "main")
        .await
        .expect("server remote");
    clone
        .ensure_remote("smutje-import", server.to_str().expect("UTF-8"))
        .await
        .expect("add the server remote");
    clone
        .push_remote("smutje-import")
        .await
        .expect("seeding the server remote pushes main");

    // Repoint `origin` at the server and checkpoint, as the import finishes.
    clone
        .set_remote_url("origin", server.to_str().expect("UTF-8"))
        .await
        .expect("repoint origin");
    clone.fetch().await.expect("fetch the server remote");
    clone
        .track_remote_bookmark()
        .await
        .expect("track main@origin");
    let checkpoint = clone
        .checkpoint("Import")
        .await
        .expect("the import checkpoint pushes");
    assert!(checkpoint.pushed);
}

#[tokio::test]
async fn clones_converge_through_remote() {
    if !require_jj().await {
        return;
    }
    let fixture = fixture().await;
    write(fixture.repo.root(), "base.txt", "base\n");
    let base = fixture
        .repo
        .checkpoint("base")
        .await
        .expect("base checkpoint");

    let second = JjRepo::clone(
        remote_url(&fixture),
        fixture.dir.path().join("second"),
        default_config(),
    )
    .await
    .expect("clone second workspace");
    write(second.root(), "second.txt", "second\n");
    let checkpoint = second
        .checkpoint("second")
        .await
        .expect("second checkpoint");
    assert!(checkpoint.pushed);

    fixture.repo.fetch().await.expect("fetch");
    fixture
        .repo
        .rebase_onto_remote()
        .await
        .expect("rebase onto remote");

    assert!(
        fixture.repo.root().join("second.txt").exists(),
        "second workspace's file should appear after rebase"
    );

    let changes = fixture.repo.list_changes(Some(20)).await.expect("log");
    assert!(
        changes.iter().any(|change| change.description == "second"),
        "change list should contain the second checkpoint: {changes:?}"
    );

    let diffs = fixture
        .repo
        .diff_range(&base.change.commit_id, "@")
        .await
        .expect("diff range");
    assert!(
        diffs
            .iter()
            .any(|diff| diff.path == "second.txt" && diff.status == ChangeStatus::Added),
        "diff range should show the second file: {diffs:?}"
    );
}

#[tokio::test]
async fn forced_conflict_is_detected_and_resolved() {
    if !require_jj().await {
        return;
    }
    let fixture = fixture().await;
    write(fixture.repo.root(), "conflict.txt", "base\n");
    fixture
        .repo
        .checkpoint("base")
        .await
        .expect("base checkpoint");

    let second = JjRepo::clone(
        remote_url(&fixture),
        fixture.dir.path().join("second"),
        default_config(),
    )
    .await
    .expect("clone second workspace");

    write(fixture.repo.root(), "conflict.txt", "first side\n");
    fixture
        .repo
        .checkpoint("first side")
        .await
        .expect("push first side");

    write(second.root(), "conflict.txt", "second side\n");
    let local = second
        .checkpoint_local("second side")
        .await
        .expect("local checkpoint");
    assert!(!local.pushed);

    second.fetch().await.expect("fetch");
    second
        .rebase_onto_remote()
        .await
        .expect("rebase onto remote");

    let conflicts = second.conflicts().await.expect("conflicts");
    assert!(
        conflicts
            .iter()
            .any(|conflict| conflict.path == "conflict.txt"),
        "expected a conflict on conflict.txt: {conflicts:?}"
    );

    let snapshot = second.snapshot().await.expect("snapshot");
    assert!(
        snapshot.change.conflicted,
        "working-copy change should be conflicted"
    );

    write(second.root(), "conflict.txt", "resolved\n");
    assert!(
        second
            .mark_conflict_resolved("conflict.txt")
            .await
            .expect("mark resolved"),
        "writing a single version should resolve the conflict"
    );
    assert!(
        second.conflicts().await.expect("conflicts").is_empty(),
        "no conflicts should remain"
    );
}

#[tokio::test]
async fn undo_and_restore_operations() {
    if !require_jj().await {
        return;
    }
    let fixture = fixture().await;
    let before = fixture.repo.operation_id().await.expect("operation id");

    write(fixture.repo.root(), "undo.txt", "undo me\n");
    fixture
        .repo
        .checkpoint_local("undo me")
        .await
        .expect("local checkpoint");

    let after = fixture.repo.operation_id().await.expect("operation id");
    assert_ne!(before, after, "checkpoint should create operations");

    fixture.repo.undo().await.expect("undo");
    let undone = fixture.repo.operation_id().await.expect("operation id");
    assert_ne!(after, undone, "undo should create a new operation");

    fixture
        .repo
        .restore_operation(&before)
        .await
        .expect("restore operation");

    let operations = fixture
        .repo
        .list_operations(Some(10))
        .await
        .expect("operation log");
    assert!(!operations.is_empty());
    assert!(operations.iter().all(|operation| !operation.id.is_empty()));
    assert!(
        operations
            .iter()
            .any(|operation| operation.description.contains("restore to operation")),
        "operation log should contain the restore: {operations:?}"
    );
}

#[tokio::test]
async fn diff_reports_added_modified_deleted_and_binary() {
    if !require_jj().await {
        return;
    }
    let fixture = fixture().await;
    let root = fixture.repo.root();

    write(root, "keep.txt", "a\nb\n");
    write(root, "gone.txt", "bye\n");
    write(root, "old.bin", vec![0u8, 1, 2, 3]);
    fixture
        .repo
        .checkpoint("base")
        .await
        .expect("base checkpoint");

    write(root, "keep.txt", "a\nc\n");
    std::fs::remove_file(root.join("gone.txt")).expect("delete gone.txt");
    write(root, "added.txt", "one\ntwo\n");
    write(root, "new.bin", vec![0u8, 9, 8, 7]);

    let diffs = fixture.repo.diff().await.expect("diff");

    let added = diffs
        .iter()
        .find(|diff| diff.path == "added.txt")
        .expect("added.txt in diff");
    assert_eq!(added.status, ChangeStatus::Added);
    assert_eq!(added.additions, 2);
    assert_eq!(added.deletions, 0);

    let modified = diffs
        .iter()
        .find(|diff| diff.path == "keep.txt")
        .expect("keep.txt in diff");
    assert_eq!(modified.status, ChangeStatus::Modified);
    assert_eq!(modified.additions, 1);
    assert_eq!(modified.deletions, 1);

    let deleted = diffs
        .iter()
        .find(|diff| diff.path == "gone.txt")
        .expect("gone.txt in diff");
    assert_eq!(deleted.status, ChangeStatus::Deleted);
    assert_eq!(deleted.additions, 0);
    assert_eq!(deleted.deletions, 1);

    let binary = diffs
        .iter()
        .find(|diff| diff.path == "new.bin")
        .expect("new.bin in diff");
    assert_eq!(binary.status, ChangeStatus::Added);
    assert!(binary.binary, "new.bin should be detected as binary");
    assert_eq!(binary.patch, "Binary files differ");
}

#[tokio::test]
async fn large_files_respect_gitignore() {
    if !require_jj().await {
        return;
    }
    let mut config = default_config();
    config.max_file_bytes = 16;
    let fixture = fixture_with_config(config).await;
    let root = fixture.repo.root();

    write(root, "big.txt", "x".repeat(100));
    write(root, "ignored.bin", "y".repeat(100));
    write(root, ".gitignore", "ignored.bin\n");

    let files = fixture.repo.large_files().await.expect("large files");

    let big = files
        .iter()
        .find(|file| file.path == "big.txt")
        .expect("big.txt should be reported");
    assert_eq!(big.bytes, 100);
    assert!(
        !files.iter().any(|file| file.path == "ignored.bin"),
        "ignored.bin should be excluded by .gitignore: {files:?}"
    );
    assert!(
        !files.iter().any(|file| file.path.contains(".jj")),
        ".jj must never be scanned: {files:?}"
    );
}
