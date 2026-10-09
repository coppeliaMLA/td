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

/// Expand any `a-b` id ranges into the ids they cover, leaving everything
/// else as it was.
///
/// `td done 567-590` is a range of list numbers, inclusive at both ends; `#`
/// is allowed on either side, as it is on a single id. A backwards range is
/// refused rather than guessed at, since it is more likely a typo than a
/// request.
pub fn expand_ranges(selectors: &[String]) -> anyhow::Result<Vec<String>> {
    let mut expanded = Vec::new();
    for raw in selectors {
        match parse_range(raw) {
            Some((start, end)) if start > end => {
                anyhow::bail!("`{raw}` runs backwards — did you mean {end}-{start}?")
            }
            Some((start, end)) => expanded.extend((start..=end).map(|id| id.to_string())),
            None => expanded.push(raw.clone()),
        }
    }
    Ok(expanded)
}

fn parse_range(raw: &str) -> Option<(usize, usize)> {
    let (start, end) = raw.trim().split_once('-')?;
    let id = |s: &str| {
        let s = s.trim();
        s.strip_prefix('#').unwrap_or(s).parse::<usize>().ok()
    };
    Some((id(start)?, id(end)?))
}

/// Resolve selectors to list numbers in `todo.txt`, refusing text.
///
/// Shared by every command that *changes* a task rather than showing one, so
/// the "an id or a tag, never text" rule lives in one place and cannot drift
/// between them. `command` names the caller, for the message you get when you
/// try anyway.
///
/// Everything is resolved before the caller touches the file, so a batch that
/// is half nonsense reports all of the bad half rather than the first bad one
/// after having already saved.
///
/// Returns the ids it found, in the order asked, and the selectors it could
/// not place.
pub fn resolve(
    tasks: &[Task],
    selectors: &[String],
    command: &str,
) -> anyhow::Result<(Vec<usize>, Vec<String>)> {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for raw in selectors {
        let selector = Selector::parse(raw);
        if !selector.names_one() {
            anyhow::bail!(
                "`td {command}` takes ids and key:value tags, not text — \
                 `td list {raw}` will give you the id"
            );
        }
        match tasks.iter().find(|t| selector.matches(t, true)) {
            Some(task) => found.push(task.id),
            None => missing.push(raw.clone()),
        }
    }
    Ok((found, missing))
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

    fn tasks() -> Vec<Task> {
        vec![
            Task::parse(1, "Buy milk ccrm:1"),
            Task::parse(2, "Pay the rent ccrm:2"),
        ]
    }

    #[test]
    fn resolve_places_ids_and_tags_and_names_what_it_cannot() {
        let (found, missing) = resolve(
            &tasks(),
            &["1".into(), "ccrm:2".into(), "ccrm:99".into()],
            "done",
        )
        .unwrap();
        assert_eq!(found, vec![1, 2]);
        assert_eq!(missing, vec!["ccrm:99".to_string()]);
    }

    #[test]
    fn resolve_refuses_text_and_names_the_command() {
        let err = resolve(&tasks(), &["rent".into()], "rm").unwrap_err();
        let message = format!("{err}");
        assert!(message.contains("`td rm` takes ids"), "{message}");
        assert!(message.contains("td list rent"), "{message}");
    }

    #[test]
    fn a_range_expands_inclusively_and_leaves_the_rest_alone() {
        let expanded = expand_ranges(&[
            "3-5".into(),
            "#8-#9".into(),
            "12".into(),
            "ccrm:4-6".into(),
        ])
        .unwrap();
        assert_eq!(expanded, vec!["3", "4", "5", "8", "9", "12", "ccrm:4-6"]);
    }

    #[test]
    fn a_backwards_range_is_refused() {
        let err = expand_ranges(&["590-567".into()]).unwrap_err();
        assert!(format!("{err}").contains("567-590"), "{err}");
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
