//! `td delete` / `td rm` — taking a task off the list without completing it.
//!
//! Takes the same handles [`crate::commands::done`] does, and refuses text for
//! the same reason: `td rm rent` removing three tasks is not something reading
//! the output undoes. [`crate::selector::resolve`] holds that rule for both.
//!
//! The tag is what makes this reachable from outside. ccrm drops a task by
//! running `td rm ccrm:42`, and finds out on its next sweep that a line it did
//! not remove has gone.

use crate::output::Printer;
use crate::selector;
use crate::todo_file::TodoFile;
use anyhow::{bail, Result};
use std::path::Path;

pub fn delete(path: &Path, selectors: &[String], printer: &Printer) -> Result<()> {
    let mut todo = TodoFile::load(path)?;

    let (valid_ids, invalid) = selector::resolve(&todo.tasks, selectors, "rm")?;

    if !invalid.is_empty() {
        printer.print_error(&format!("Tasks not found: {:?}", invalid));
    }

    if valid_ids.is_empty() {
        bail!("No valid tasks to delete");
    }

    // Read them before they go, so the report can name what it removed.
    let deleted_tasks: Vec<String> = valid_ids
        .iter()
        .filter_map(|&id| {
            todo.get_task(id)
                .map(|t| format!("{}: {}", id, t.description.clone()))
        })
        .collect();

    todo.remove_tasks(&valid_ids);
    todo.save()?;

    for task in deleted_tasks {
        printer.print_success(&format!("Deleted {}", task));
    }

    Ok(())
}
