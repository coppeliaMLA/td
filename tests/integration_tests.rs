use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

fn td() -> Command {
    Command::cargo_bin("td").unwrap()
}

#[test]
fn test_help() {
    td().arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("A CLI tool for managing todo.txt files"));
}

#[test]
fn test_version() {
    td().arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("td"));
}

#[test]
fn test_add_task() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");

    td().args(["-f", todo_path.to_str().unwrap(), "add", "Buy groceries +shopping @errands"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Added:"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("Buy groceries"));
    assert!(content.contains("+shopping"));
    assert!(content.contains("@errands"));
}

#[test]
fn test_add_task_with_priority() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");

    td().args(["-f", todo_path.to_str().unwrap(), "add", "(A)", "Important task"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("(A)"));
    assert!(content.contains("Important task"));
}

#[test]
fn test_list_empty() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No tasks found"));
}

#[test]
fn test_list_tasks() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "(A) Task one\n(B) Task two\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Task one"))
        .stdout(predicate::str::contains("Task two"));
}

#[test]
fn test_list_filter_by_priority() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "(A) Task one\n(B) Task two\n(C) Task three\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "list", "A"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Task one"))
        .stdout(predicate::str::contains("Task two").not());
}

#[test]
fn test_list_filter_by_priority_range() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "(A) Task one\n(B) Task two\n(C) Task three\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "list", "A-B"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Task one"))
        .stdout(predicate::str::contains("Task two"))
        .stdout(predicate::str::contains("Task three").not());
}

#[test]
fn test_list_filter_by_project() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one +work\nTask two +home\nTask three +work\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "list", "+work"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Task one"))
        .stdout(predicate::str::contains("Task three"))
        .stdout(predicate::str::contains("Task two").not());
}

#[test]
fn test_list_filter_by_context() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one @phone\nTask two @email\nTask three @phone\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "list", "@phone"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Task one"))
        .stdout(predicate::str::contains("Task three"))
        .stdout(predicate::str::contains("Task two").not());
}

#[test]
fn test_done_single_task() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\nTask two\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Marked task 1 as done"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("x "));
}

#[test]
fn test_done_multiple_tasks() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\nTask two\nTask three\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "1", "3"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Marked task 1 as done"))
        .stdout(predicate::str::contains("Marked task 3 as done"));
}

#[test]
fn test_done_invalid_id() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "99"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn test_done_recurring_task() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    // strict (+) recurrence gives a deterministic next due date
    fs::write(&todo_path, "Pay rent due:2020-01-15 rec:+1m\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Created recurring task"));

    let content = fs::read_to_string(&todo_path).unwrap();
    // original is completed
    assert!(content.contains("x "));
    // a fresh, open occurrence exists with the advanced due date
    assert!(content.contains("due:2020-02-15"));
    assert!(content.contains("rec:+1m"));
    // the new occurrence is not marked complete
    assert!(content.lines().any(|l| !l.starts_with("x ") && l.contains("due:2020-02-15")));
}

#[test]
fn test_done_recurring_without_due_warns() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Standup rec:1d\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("no due: date"));

    let content = fs::read_to_string(&todo_path).unwrap();
    // only the completed original, no new occurrence
    assert_eq!(content.lines().filter(|l| !l.trim().is_empty()).count(), 1);
}

#[test]
fn test_done_recurring_malformed_rec_warns() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    // stray space after rec: — a common mistake that silently parses no tag
    fs::write(&todo_path, "Pay rent due:2026-06-24 rec: +1m\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("malformed rec: tag"));

    let content = fs::read_to_string(&todo_path).unwrap();
    // only the completed original, no new occurrence
    assert_eq!(content.lines().filter(|l| !l.trim().is_empty()).count(), 1);
}

#[test]
fn test_done_recurring_no_completion_date_prepended() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Pay rent due:2020-01-15 rec:+1m\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "done", "1"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    // the new occurrence should start with the description, not a date stamp
    assert!(content
        .lines()
        .any(|l| l.starts_with("Pay rent") && l.contains("due:2020-02-15")));
}

#[test]
fn test_delete_task() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\nTask two\nTask three\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "delete", "2"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Deleted"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("Task one"));
    assert!(!content.contains("Task two"));
    assert!(content.contains("Task three"));
}

#[test]
fn test_delete_multiple_tasks() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\nTask two\nTask three\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "rm", "1", "3"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(!content.contains("Task one"));
    assert!(content.contains("Task two"));
    assert!(!content.contains("Task three"));
}

#[test]
fn test_append_text() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\nTask two\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "append", "1", "+project"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("Task one +project"));
}

#[test]
fn test_prepend_text() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\nTask two\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "prepend", "1", "URGENT:"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("URGENT: Task one"));
}

#[test]
fn test_priority_set() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\nTask two\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "priority", "A", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Set priority to (A)"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("(A)"));
}

#[test]
fn test_priority_remove() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "(A) Task one\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "priority", "-", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Removed priority"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(!content.contains("(A)"));
}

#[test]
fn test_replace_text() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one @today\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "replace", "-i", "1", "-s", "@today", "-r", "@tomorrow"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(!content.contains("@today"));
    assert!(content.contains("@tomorrow"));
}

#[test]
fn test_update_time_context() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one @today\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "update", "nextweek", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("@nextweek"));

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("@nextweek"));
    assert!(!content.contains("@today"));
}

#[test]
fn test_long_grass() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(
        &todo_path,
        "(A) 2026-01-02 Task one @today due:2026-12-01 +work\nTask two due: 2026-10-01 @thisweek\nTask three\n",
    )
    .unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "lg", "1", "2", "3"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert_eq!(
        content,
        "(C) 2026-01-02 Task one +work @nextquarter\n(C) Task two @nextquarter\n(C) Task three @nextquarter\n"
    );
}

#[test]
fn test_archive() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    let done_path = dir.path().join("done.txt");
    fs::write(&todo_path, "Task one\nx 2024-01-15 Completed task\nTask three\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "archive", "-d", done_path.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Archived 1 completed"));

    let todo_content = fs::read_to_string(&todo_path).unwrap();
    let done_content = fs::read_to_string(&done_path).unwrap();

    assert!(todo_content.contains("Task one"));
    assert!(!todo_content.contains("Completed task"));
    assert!(done_content.contains("Completed task"));
}

#[test]
fn test_time_update_command() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one @tomorrow\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "time-update"])
        .assert()
        .success();
}

#[test]
fn test_time_update_due_overdue_becomes_today() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    // A due date far in the past is always overdue -> @today, regardless of run date.
    fs::write(&todo_path, "Pay bill due:2000-01-01\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "time-update"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("@today"));
    assert!(content.contains("due:2000-01-01")); // due tag is preserved
}

#[test]
fn test_time_update_due_replaces_existing_context() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    // Stale @nextmonth should be overridden by the (overdue) due date.
    fs::write(&todo_path, "Pay bill due:2000-01-01 @nextmonth\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "time-update"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("@today"));
    assert!(!content.contains("@nextmonth"));
}

#[test]
fn test_time_update_far_future_due_unchanged() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    // Far-future due date is beyond next quarter -> no time context applied.
    fs::write(&todo_path, "Plan thing due:2999-12-31\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "time-update"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(!content.contains("@today"));
    assert!(!content.contains("@tomorrow"));
}

#[test]
fn test_completions_bash() {
    td().args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("_td()"));
}

#[test]
fn test_completions_zsh() {
    td().args(["completions", "zsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("#compdef td"));
}

#[test]
fn test_completions_fish() {
    td().args(["completions", "fish"])
        .assert()
        .success()
        .stdout(predicate::str::contains("complete"));
}

#[test]
fn test_config_path() {
    td().args(["config", "path"])
        .assert()
        .success();
}

#[test]
fn test_config_show() {
    td().args(["config", "show"])
        .assert()
        .success()
        .stdout(predicate::str::contains("todo_file"));
}

#[test]
fn test_no_color_flag() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "(A) Important task\n").unwrap();

    td().args(["--no-color", "-f", todo_path.to_str().unwrap(), "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Important task"));
}

#[test]
fn test_ls_alias() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "ls"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Task one"));
}

#[test]
fn test_pri_alias() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    fs::write(&todo_path, "Task one\n").unwrap();

    td().args(["-f", todo_path.to_str().unwrap(), "pri", "B", "1"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("(B)"));
}

#[test]
fn test_workflow_add_list_done_archive() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");
    let done_path = dir.path().join("done.txt");

    // Add a task
    td().args(["-f", todo_path.to_str().unwrap(), "add", "(A)", "Complete project +work"])
        .assert()
        .success();

    // List it
    td().args(["-f", todo_path.to_str().unwrap(), "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Complete project"));

    // Mark as done
    td().args(["-f", todo_path.to_str().unwrap(), "done", "1"])
        .assert()
        .success();

    // Archive it
    td().args(["-f", todo_path.to_str().unwrap(), "archive", "-d", done_path.to_str().unwrap()])
        .assert()
        .success();

    // Verify it's in done.txt
    let done_content = fs::read_to_string(&done_path).unwrap();
    assert!(done_content.contains("Complete project"));

    // Verify todo.txt is empty (or has just a newline)
    let todo_content = fs::read_to_string(&todo_path).unwrap();
    assert!(!todo_content.contains("Complete project"));
}

#[test]
fn test_special_characters_in_task() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");

    td().args(["-f", todo_path.to_str().unwrap(), "add", "Task with 'quotes' and \"double quotes\""])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("quotes"));
}

#[test]
fn test_unicode_in_task() {
    let dir = tempdir().unwrap();
    let todo_path = dir.path().join("todo.txt");

    td().args(["-f", todo_path.to_str().unwrap(), "add", "Task with émojis 🎉 and üñíçödé"])
        .assert()
        .success();

    let content = fs::read_to_string(&todo_path).unwrap();
    assert!(content.contains("émojis"));
    assert!(content.contains("🎉"));
}
