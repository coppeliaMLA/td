//! `td task` — everything td knows about one task, including whether it is done.
//!
//! `td list` answers "what is on the list?"; this answers "what became of *that*
//! one?". The difference matters to anything holding a reference to a task it
//! did not write — ccrm raises tasks here and needs to find out later that you
//! ticked one off — and a line number cannot be that reference, because every
//! delete and every archive renumbers the file.
//!
//! So a selector is an id *or* a `key:value` tag *or* a scrap of text, and a
//! tag is the one of those three that survives. A tool that stamps its own tag
//! on the lines it adds (`ccrm:42`) can ask about them for as long as they
//! exist. Which is also why this looks in `done.txt`: a task archived out of
//! `todo.txt` has not stopped being an answer to "was it completed?" — it has
//! become the clearest possible one.

use crate::output::Printer;
use crate::task::Task;
use crate::todo_file::TodoFile;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// One task, and which file it was found in.
pub struct Found {
    pub task: Task,
    /// `"todo"` or `"done"` — whether it is still on the list or archived.
    pub file: &'static str,
    pub path: PathBuf,
}

/// How a task was asked for.
enum Selector {
    /// A line number in `todo.txt`. Not looked for in `done.txt`: the ids
    /// there are that file's own line numbers and mean something else.
    Id(usize),
    /// A `key:value` tag, e.g. `ccrm:42`. The only stable handle.
    Tag(String, String),
    /// A case-insensitive scrap of the description.
    Text(String),
}

impl Selector {
    fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        // `#3` as well as `3`, because that is how the listing reads.
        let bare = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if let Ok(id) = bare.parse::<usize>() {
            return Selector::Id(id);
        }
        // A tag needs a key and a value either side of the colon, matching
        // how `Task` extracts them, so `ccrm:42` is a tag and `:30` is not.
        if let Some((key, value)) = trimmed.split_once(':') {
            if !key.is_empty() && !value.is_empty() && !key.contains(char::is_whitespace) {
                return Selector::Tag(key.to_string(), value.to_string());
            }
        }
        Selector::Text(trimmed.to_lowercase())
    }

    fn matches(&self, task: &Task, in_todo_file: bool) -> bool {
        match self {
            Selector::Id(id) => in_todo_file && task.id == *id,
            Selector::Tag(key, value) => task
                .tags
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case(key) && v == value),
            Selector::Text(needle) => task.description.to_lowercase().contains(needle),
        }
    }
}

/// Every task matching any of `selectors`, from `todo.txt` and then `done.txt`.
///
/// Separate from [`task`] so that ccrm-shaped callers — and the tests — can
/// have the answer without the printing.
pub fn find(todo_path: &Path, done_path: &Path, selectors: &[String]) -> Result<Vec<Found>> {
    let selectors: Vec<Selector> = selectors.iter().map(|s| Selector::parse(s)).collect();
    let mut found = Vec::new();

    for (path, label, in_todo_file) in [(todo_path, "todo", true), (done_path, "done", false)] {
        // A missing done.txt is the normal state of a list nobody has archived
        // yet, not a failure to report.
        let todo = TodoFile::load_or_create(path)?;
        for task in todo.tasks {
            if selectors.iter().any(|s| s.matches(&task, in_todo_file)) {
                found.push(Found {
                    task,
                    file: label,
                    path: path.to_path_buf(),
                });
            }
        }
    }

    Ok(found)
}

pub fn task(
    todo_path: &Path,
    done_path: &Path,
    selectors: &[String],
    json: bool,
    printer: &Printer,
) -> Result<()> {
    let found = find(todo_path, done_path, selectors)?;

    if json {
        // An empty array rather than an error: "no such task" is an answer a
        // machine wants to act on, not a failure it has to parse out of stderr.
        println!("{}", as_json(&found));
        return Ok(());
    }

    if found.is_empty() {
        printer.print_warning(&format!("No task matching {}", selectors.join(", ")));
        return Ok(());
    }

    for (index, entry) in found.iter().enumerate() {
        if index > 0 {
            println!();
        }
        print_detail(entry, printer);
    }

    Ok(())
}

fn print_detail(entry: &Found, printer: &Printer) {
    let task = &entry.task;
    let status = if task.is_completed { "done" } else { "open" };

    println!("{:>3}  {}  {}", task.id, status, printer.format_task(task));

    let mut rows: Vec<(&str, String)> = vec![("file", entry.path.display().to_string())];
    if let Some(date) = task.creation_date {
        rows.push(("created", date.to_string()));
    }
    if let Some(date) = task.completion_date {
        rows.push(("completed", date.to_string()));
    }
    if let Some(p) = task.priority {
        rows.push(("priority", p.to_string()));
    }
    if let Some(due) = task.due() {
        rows.push(("due", due.to_string()));
    }
    if let Some(rec) = task.recurrence() {
        rows.push(("recurs", rec.to_string()));
    }
    if !task.projects.is_empty() {
        rows.push(("projects", task.projects.join(", ")));
    }
    if !task.contexts.is_empty() {
        rows.push(("contexts", task.contexts.join(", ")));
    }
    if !task.tags.is_empty() {
        let tags: Vec<String> = task.tags.iter().map(|(k, v)| format!("{k}:{v}")).collect();
        rows.push(("tags", tags.join(" ")));
    }
    rows.push(("raw", task.raw.clone()));

    for (key, value) in rows {
        println!("     {key:<10} {value}");
    }
}

/// The same facts, for a caller that is not a person.
///
/// Written by hand rather than derived, so that `Task` stays a parser and this
/// stays a stable contract: ccrm reads `completed` and `tags.ccrm`, and neither
/// should move because a field was renamed in there.
fn as_json(found: &[Found]) -> String {
    let objects: Vec<String> = found
        .iter()
        .map(|entry| {
            let task = &entry.task;
            let mut fields = vec![
                format!("\"id\":{}", task.id),
                format!("\"file\":{}", quote(entry.file)),
                format!("\"path\":{}", quote(&entry.path.display().to_string())),
                format!("\"completed\":{}", task.is_completed),
                format!(
                    "\"completion_date\":{}",
                    opt(task.completion_date.map(|d| d.to_string()))
                ),
                format!(
                    "\"creation_date\":{}",
                    opt(task.creation_date.map(|d| d.to_string()))
                ),
                format!("\"priority\":{}", opt(task.priority.map(|p| p.to_string()))),
                format!("\"description\":{}", quote(&task.description)),
                format!("\"raw\":{}", quote(&task.raw)),
                format!("\"due\":{}", opt(task.due().map(|d| d.to_string()))),
                format!(
                    "\"recurrence\":{}",
                    opt(task.recurrence().map(str::to_string))
                ),
                format!("\"projects\":{}", array(&task.projects)),
                format!("\"contexts\":{}", array(&task.contexts)),
            ];
            // First value wins, matching `Task::tag`, so the object and the
            // accessor cannot disagree about a line with a repeated key.
            let mut seen: Vec<&str> = Vec::new();
            let mut tags: Vec<String> = Vec::new();
            for (key, value) in &task.tags {
                if seen.contains(&key.as_str()) {
                    continue;
                }
                seen.push(key);
                tags.push(format!("{}:{}", quote(key), quote(value)));
            }
            fields.push(format!("\"tags\":{{{}}}", tags.join(",")));
            format!("{{{}}}", fields.join(","))
        })
        .collect();
    format!("[{}]", objects.join(","))
}

fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn opt(value: Option<String>) -> String {
    match value {
        Some(v) => quote(&v),
        None => "null".to_string(),
    }
}

fn array(values: &[String]) -> String {
    let items: Vec<String> = values.iter().map(|v| quote(v)).collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn files(todo: &str, done: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempdir().unwrap();
        let todo_path = dir.path().join("todo.txt");
        let done_path = dir.path().join("done.txt");
        fs::write(&todo_path, todo).unwrap();
        if !done.is_empty() {
            fs::write(&done_path, done).unwrap();
        }
        (dir, todo_path, done_path)
    }

    #[test]
    fn a_task_is_found_by_its_line_number() {
        let (_dir, todo, done) = files("Task one\nTask two\n", "");
        let found = find(&todo, &done, &["2".into()]).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].task.description, "Task two");
        assert_eq!(found[0].file, "todo");
    }

    #[test]
    fn a_hash_prefix_reads_as_a_line_number_too() {
        let (_dir, todo, done) = files("Task one\n", "");
        assert_eq!(find(&todo, &done, &["#1".into()]).unwrap().len(), 1);
    }

    #[test]
    fn a_tag_finds_the_task_wherever_it_has_got_to() {
        // The whole point: the line moved to done.txt and its number changed,
        // and the tag still answers.
        let (_dir, todo, done) = files("Something else ccrm:9\n", "x 2026-08-25 Reply ccrm:42\n");
        let found = find(&todo, &done, &["ccrm:42".into()]).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].task.is_completed);
        assert_eq!(found[0].file, "done");
    }

    #[test]
    fn a_completed_task_still_in_todo_txt_reads_as_done() {
        // `td done` marks in place; only `td archive` moves it.
        let (_dir, todo, done) = files("x 2026-08-25 Reply ccrm:42\n", "");
        let found = find(&todo, &done, &["ccrm:42".into()]).unwrap();
        assert!(found[0].task.is_completed);
        assert_eq!(found[0].file, "todo");
    }

    #[test]
    fn several_selectors_are_answered_in_one_go() {
        let (_dir, todo, done) = files("A ccrm:1\nB ccrm:2\nC ccrm:3\n", "");
        let found = find(&todo, &done, &["ccrm:1".into(), "ccrm:3".into()]).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].task.description, "A ccrm:1");
        assert_eq!(found[1].task.description, "C ccrm:3");
    }

    #[test]
    fn a_selector_that_matches_nothing_is_simply_absent() {
        let (_dir, todo, done) = files("A ccrm:1\n", "");
        let found = find(&todo, &done, &["ccrm:1".into(), "ccrm:99".into()]).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(as_json(&find(&todo, &done, &["ccrm:99".into()]).unwrap()), "[]");
    }

    #[test]
    fn a_line_number_is_not_looked_for_in_done_txt() {
        // done.txt has its own line 1, and it is not task 1.
        let (_dir, todo, done) = files("Still open\n", "x 2026-08-25 Long finished\n");
        let found = find(&todo, &done, &["1".into()]).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].task.description, "Still open");
    }

    #[test]
    fn text_matches_the_description_either_way_up() {
        let (_dir, todo, done) = files("Pay the RENT due:2026-09-01\n", "");
        assert_eq!(find(&todo, &done, &["rent".into()]).unwrap().len(), 1);
    }

    #[test]
    fn a_missing_done_file_is_not_an_error() {
        let (_dir, todo, done) = files("A ccrm:1\n", "");
        assert!(!done.exists());
        assert_eq!(find(&todo, &done, &["ccrm:1".into()]).unwrap().len(), 1);
    }

    #[test]
    fn the_json_carries_what_a_caller_came_for() {
        let (_dir, todo, done) = files(
            "x 2026-08-25 2026-08-20 Reply to Magda +glasseye @admin due:2026-08-24 ccrm:42\n",
            "",
        );
        let json = as_json(&find(&todo, &done, &["ccrm:42".into()]).unwrap());
        assert!(json.contains("\"completed\":true"));
        assert!(json.contains("\"completion_date\":\"2026-08-25\""));
        assert!(json.contains("\"creation_date\":\"2026-08-20\""));
        assert!(json.contains("\"due\":\"2026-08-24\""));
        assert!(json.contains("\"ccrm\":\"42\""));
        assert!(json.contains("\"projects\":[\"glasseye\"]"));
        assert!(json.contains("\"contexts\":[\"admin\"]"));
    }

    #[test]
    fn a_quote_in_a_task_does_not_break_the_json() {
        let (_dir, todo, done) = files("Reply to \"Magda\" ccrm:1\n", "");
        let json = as_json(&find(&todo, &done, &["ccrm:1".into()]).unwrap());
        assert!(json.contains("Reply to \\\"Magda\\\""));
    }

    #[test]
    fn a_selector_with_no_key_falls_back_to_text() {
        // `:30` has no tag key, so it is looked for in the description.
        let (_dir, todo, done) = files("Ring back at 4:30\n", "");
        assert_eq!(find(&todo, &done, &[":30".into()]).unwrap().len(), 1);
    }
}
