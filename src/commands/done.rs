//! `td done` — the one place a task is completed.
//!
//! Takes the same handles [`crate::commands::show`] does, minus one: a list
//! number or a `key:value` tag, but not a scrap of text. Showing you three
//! tasks that match "rent" is helpful; completing all three is not something
//! the output can undo.
//!
//! The tag is what makes this reachable from outside. ccrm raises tasks here
//! and stamps `ccrm:42` on the line, so `td done ccrm:42` closes the right one
//! however far the file has been renumbered since — which is what lets a
//! button in ccrm's dashboard tick a task off the list rather than quietly
//! disagreeing with it.

use crate::output::Printer;
use crate::selector::Selector;
use crate::todo_file::TodoFile;
use anyhow::{bail, Result};
use std::path::Path;

pub fn done(path: &Path, selectors: &[String], printer: &Printer) -> Result<()> {
    let mut todo = TodoFile::load(path)?;
    let today = chrono::Local::now().date_naive();

    // Resolve every selector to a list number before touching anything, so a
    // batch that is half nonsense reports all of it rather than the first bad
    // one after having already written the file.
    let mut wanted: Vec<(String, usize)> = Vec::new();
    let mut not_found: Vec<String> = Vec::new();
    for raw in selectors {
        let selector = Selector::parse(raw);
        if !selector.names_one() {
            bail!(
                "`td done` takes ids and key:value tags, not text — \
                 `td list {raw}` will give you the id"
            );
        }
        match todo.tasks.iter().find(|t| selector.matches(t, true)) {
            Some(task) => wanted.push((raw.clone(), task.id)),
            None => not_found.push(raw.clone()),
        }
    }

    let mut marked = Vec::new();
    let mut new_tasks = Vec::new();
    let mut rec_warnings = Vec::new();

    for (_, id) in &wanted {
        let id = *id;
        if let Some(task) = todo.get_task_mut(id) {
            if task.is_completed {
                printer.print_warning(&format!("Task {} is already completed", id));
            } else {
                task.mark_done();
                marked.push(id);

                // Spawn the next occurrence of a recurring task, or explain why
                // a recurrence-looking task didn't produce one.
                if task.recurrence().is_some() {
                    match task.next_occurrence(today) {
                        Some(next) => new_tasks.push(next),
                        None if task.due().is_none() => rec_warnings.push(format!(
                            "Task {} has a rec: tag but no due: date; no recurring task created",
                            id
                        )),
                        None => rec_warnings.push(format!(
                            "Task {} has an unrecognized rec: spec (use e.g. rec:1w or rec:+1m); no recurring task created",
                            id
                        )),
                    }
                } else if task.has_recurrence_marker() {
                    rec_warnings.push(format!(
                        "Task {} has a malformed rec: tag (write rec:+1m, not rec: +1m); no recurring task created",
                        id
                    ));
                }
            }
        }
    }

    if !not_found.is_empty() {
        printer.print_error(&format!("Tasks not found: {:?}", not_found));
    }

    if marked.is_empty() {
        bail!("No tasks were marked as done");
    }

    // Add the recurring successors, remembering their rendered form to report.
    let mut created = Vec::new();
    for task in new_tasks {
        let rendered = task.to_string();
        todo.add_task(task);
        created.push(rendered);
    }

    todo.save()?;

    for id in &marked {
        printer.print_success(&format!("Marked task {} as done", id));
    }

    for rendered in &created {
        printer.print_success(&format!("Created recurring task: {}", rendered));
    }

    for warning in &rec_warnings {
        printer.print_warning(warning);
    }

    Ok(())
}
