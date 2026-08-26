//! How a task is named on the command line.
//!
//! Three ways, and they are not interchangeable:
//!
//! - a **list number**, which is what `td list` prints and what you type
//!   straight afterwards. It is a line number, so every delete and every
//!   archive changes it.
//! - a **`key:value` tag**, which is written onto the line and therefore
//!   survives all of that — including the move into `done.txt`. This is the
//!   handle another program should hold: ccrm stamps `ccrm:42` on the lines it
//!   adds and asks after them by that for as long as they exist.
//! - a **scrap of text**, matched against the description. Convenient for
//!   finding something, and too loose to act on — see [`Selector::names_one`].

use crate::task::Task;

/// How a task was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Selector {
    /// A line number in `todo.txt`. Not looked for in `done.txt`: the ids
    /// there are that file's own line numbers and mean something else.
    Id(usize),
    /// A `key:value` tag, e.g. `ccrm:42`. The only stable handle.
    Tag(String, String),
    /// A case-insensitive scrap of the description.
    Text(String),
}

impl Selector {
    pub fn parse(raw: &str) -> Self {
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

    /// Whether this names *one particular task* rather than describing a set.
    ///
    /// An id and a tag do; a scrap of text does not. The distinction is the
    /// difference between a command that shows you things and one that changes
    /// them: `td task rent` listing three tasks is helpful, and `td done rent`
    /// completing three tasks — two of which you had forgotten were on the
    /// list — is not something you can undo by reading the output.
    pub fn names_one(&self) -> bool {
        !matches!(self, Selector::Text(_))
    }

    pub fn matches(&self, task: &Task, in_todo_file: bool) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_a_list_number_with_or_without_the_hash() {
        assert_eq!(Selector::parse("3"), Selector::Id(3));
        assert_eq!(Selector::parse("#3"), Selector::Id(3));
        assert_eq!(Selector::parse("  7 "), Selector::Id(7));
    }

    #[test]
    fn a_key_and_a_value_either_side_of_a_colon_is_a_tag() {
        assert_eq!(
            Selector::parse("ccrm:42"),
            Selector::Tag("ccrm".into(), "42".into())
        );
    }

    #[test]
    fn anything_else_is_text_and_is_lowercased_once() {
        assert_eq!(Selector::parse("Rent"), Selector::Text("rent".into()));
        // No key before the colon, so not a tag.
        assert_eq!(Selector::parse(":30"), Selector::Text(":30".into()));
    }

    #[test]
    fn only_an_id_or_a_tag_names_one_task() {
        assert!(Selector::parse("3").names_one());
        assert!(Selector::parse("ccrm:42").names_one());
        assert!(!Selector::parse("rent").names_one());
    }

    #[test]
    fn a_tag_matches_wherever_the_task_has_got_to() {
        let task = Task::parse(1, "x 2026-08-26 Reply ccrm:42");
        assert!(Selector::parse("ccrm:42").matches(&task, false));
        // A list number means nothing outside todo.txt.
        assert!(!Selector::parse("1").matches(&task, false));
        assert!(Selector::parse("1").matches(&task, true));
    }
}
