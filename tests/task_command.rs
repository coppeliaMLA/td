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

/// The other half of the handle: having found the task by its tag, close it by
/// the same tag. This is what ccrm's Done button drives.
#[test]
fn a_task_can_be_completed_by_its_tag() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    let path = todo_path.to_str().unwrap();

    // Two lines, so completing the second proves the tag picked it out rather
    // than the number happening to agree.
    td().args(["-f", path, "add", "Buy milk"]).assert().success();
    td().args(["-f", path, "add", "Reply to Magda ccrm:42"])
        .assert()
        .success();

    td().args(["-f", path, "done", "ccrm:42"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Marked task 2 as done"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("x "), "{content}");
    assert!(content.lines().next().unwrap().starts_with("Buy milk"));

    td().args(["-f", path, "task", "ccrm:42", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"completed\":true"));
}

#[test]
fn completing_by_text_is_refused_rather_than_guessed_at() {
    // `td task rent` showing three is helpful; `td done rent` completing three
    // is not something reading the output undoes.
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Pay the rent\nChase the rent review\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "rent"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("ids and key:value tags"));

    // And nothing was touched on the way to saying so.
    assert_eq!(
        fs::read_to_string(&todo_path).unwrap(),
        "Pay the rent\nChase the rent review\n"
    );
}

#[test]
fn a_tag_that_names_nothing_is_reported_and_changes_nothing() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Buy milk ccrm:1\n").unwrap();
    let path = todo_path.to_str().unwrap();

    td().args(["-f", path, "done", "ccrm:99"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("ccrm:99"));

    assert_eq!(fs::read_to_string(&todo_path).unwrap(), "Buy milk ccrm:1\n");
}

/// A batch that is half nonsense reports the bad half and still does the good
/// half — the resolution happens before anything is written.
#[test]
fn the_ones_that_resolve_are_completed_and_the_rest_are_named() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "First ccrm:1\nSecond ccrm:2\n").unwrap();
    let path = todo_path.to_str().unwrap();

    td().args(["-f", path, "done", "ccrm:1", "ccrm:99", "2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Marked task 1 as done"))
        .stdout(predicate::str::contains("Marked task 2 as done"))
        .stderr(predicate::str::contains("ccrm:99"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert_eq!(content.lines().filter(|l| l.starts_with("x ")).count(), 2);
}

/// Recurrence still works when the task was named by its tag rather than its
/// number: the successor is spawned exactly as `td done 1` would.
#[test]
fn a_recurring_task_completed_by_tag_still_spawns_its_successor() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Pay rent due:2026-08-01 rec:+1m ccrm:7\n").unwrap();
    let path = todo_path.to_str().unwrap();

    td().args(["-f", path, "done", "ccrm:7"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Created recurring task"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("due:2026-09-01"), "{content}");
}

/// Dropping a task from outside: ccrm removes a line it no longer wants by the
/// tag it stamped on it, never by a line number it would have to look up first.
#[test]
fn a_task_can_be_deleted_by_its_tag() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    let path = todo_path.to_str().unwrap();
    fs::write(&todo_path, "Buy milk ccrm:1\nReply to Magda ccrm:2\nPay rent\n").unwrap();

    td().args(["-f", path, "rm", "ccrm:2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Deleted 2: Reply to Magda"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert_eq!(content, "Buy milk ccrm:1\nPay rent\n");

    // And it is gone from td's answer, which is how ccrm learns of it.
    td().args(["-f", path, "task", "ccrm:2", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[]"));
}

#[test]
fn deleting_by_text_is_refused_rather_than_guessed_at() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Pay the rent\nChase the rent review\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "rm", "rent"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("`td rm` takes ids"));

    assert_eq!(
        fs::read_to_string(&todo_path).unwrap(),
        "Pay the rent\nChase the rent review\n"
    );
}

/// `text` is what the task says; `description` is the line as written. A caller
/// keeping its own copy of the title wants the first and would have to
/// re-implement td's parsing to get it.
#[test]
fn the_json_carries_the_text_apart_from_the_markup() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(
        &todo_path,
        "(A) Reply to Magda Woods +q3-outreach @admin due:2026-08-24 ccrm:42\n",
    )
    .unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "task", "ccrm:42", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"text\":\"Reply to Magda Woods\""))
        .stdout(predicate::str::contains("+q3-outreach"));
}
