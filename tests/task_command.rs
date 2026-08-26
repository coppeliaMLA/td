//! `td task` from the outside — the end another tool holds on to.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

fn td() -> Command {
    Command::cargo_bin("td").unwrap()
}

/// Add a tagged task, tick it off, archive it out of todo.txt — and `td task`
/// still says it was completed. This is the whole reason the command exists:
/// by then its line number has gone and only the tag is left.
#[test]
fn a_tag_is_followed_into_done_txt() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    let path = todo_path.to_str().unwrap();

    td().args(["-f", path, "add", "Reply to Magda @admin ccrm:42"])
        .assert()
        .success();

    td().args(["-f", path, "task", "ccrm:42"])
        .assert()
        .success()
        .stdout(predicate::str::contains("open"))
        .stdout(predicate::str::contains("Reply to Magda"));

    td().args(["-f", path, "done", "1"]).assert().success();
    td().args(["-f", path, "archive"]).assert().success();

    td().args(["-f", path, "task", "ccrm:42", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"completed\":true"))
        .stdout(predicate::str::contains("\"file\":\"done\""))
        .stdout(predicate::str::contains("\"ccrm\":\"42\""));
}

/// One call, many tasks — so a caller watching fifty of them spawns one
/// process rather than fifty.
#[test]
fn several_selectors_are_answered_at_once() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    let path = todo_path.to_str().unwrap();

    td().args(["-f", path, "add", "First ccrm:1"])
        .assert()
        .success();
    td().args(["-f", path, "add", "Second ccrm:2"])
        .assert()
        .success();

    // The third matches nothing, and is simply absent rather than fatal.
    td().args(["-f", path, "task", "ccrm:1", "ccrm:2", "ccrm:3", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("First"))
        .stdout(predicate::str::contains("Second"))
        .stdout(predicate::str::contains("ccrm:3").not());
}

#[test]
fn nothing_found_is_an_answer_not_a_failure() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Buy milk\n").unwrap();
    let path = todo_path.to_str().unwrap();

    td().args(["-f", path, "task", "ccrm:99"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No task matching"));

    td().args(["-f", path, "task", "ccrm:99", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[]"));
}

#[test]
fn a_task_can_still_be_asked_for_by_its_number() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "(B) Buy milk due:2026-09-01\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "task", "2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No task matching"));

    td().args(["-f", todo_path.to_str().unwrap(), "task", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Buy milk"))
        .stdout(predicate::str::contains("2026-09-01"));
}
