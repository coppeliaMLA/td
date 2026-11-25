# td - Todo.txt CLI Manager

A command-line tool for managing todo.txt files with automatic time context management.

## Features

- **Task Management**: Add, delete, modify, and complete tasks
- **Batch Operations**: Apply operations to multiple tasks by ID
- **Smart Filtering**: Filter by projects (`+project`), contexts (`@context`), and priorities (`A-B`)
- **Time Contexts**: Automatic management of time-based contexts (`@today`, `@tomorrow`, `@thisweek`, etc.)
- **Recurring Tasks**: Tasks tagged with `rec:` and `due:` auto-create their next occurrence on completion
- **Task Lookup**: `td task` shows everything about one task — including whether it was completed — found by id, by `key:value` tag, or by text

## Installation

### Prerequisites

- Rust 1.70+ and Cargo
- A todo.txt file (default location: `~/todo.txt`)

### Building from Source

```bash
# Clone or navigate to the project directory
cd td

# Build the release version
cargo build --release

# The binary will be at ./target/release/td
# Optionally, copy it to your PATH
cp ./target/release/td ~/.local/bin/
```

## Usage

### Adding Tasks

```bash
td add "(A) Download files @admin +agtk @today"
td add "Call mom +family @phone"
td add "(B) Review report +work @tomorrow"
```

### Completing Tasks

Mark tasks as done by their line numbers:

```bash
td done 23 45 12
td done 567-590        # a range of ids, inclusive
td done ccrm:42        # by key:value tag, for a task another tool added
```

### Recurring Tasks

A task that carries a `rec:` tag automatically spawns its next occurrence when
you mark it done. Recurrence is anchored on a `due:` date, so a recurring task
needs both tags:

```bash
td add "Pay rent due:2026-07-01 rec:+1m"
td add "Water plants due:2026-06-26 rec:3d"
```

The `rec:` spec is `<count><unit>`, where unit is one of `d` (days), `w`
(weeks), `m` (months), `y` (years):

- `rec:3d` — **non-strict**: the next due date is offset from the day you
  completed the task. Good for "do it again N days after I last did it".
- `rec:+1m` — **strict** (leading `+`): the next due date is offset from the
  task's *old due date*, so it never drifts. Good for fixed schedules like rent
  on the 1st.

When you complete a recurring task, the original is marked done and a fresh,
open copy is created with the due date advanced (the original creation date, if
any, is carried over unchanged).

Each tag must be a single token, so write `rec:+1m`, not `rec: +1m`. If a
recurrence can't be created — a `rec:` tag with no `due:` date, an unrecognized
spec, or a stray space that leaves a bare `rec:` — the task is completed
normally and a warning explains why.

### Deleting Tasks

```bash
td delete 5 10 15
td rm 5 10 15          # alias
td rm ccrm:42          # by key:value tag, for a task another tool added
```

### Modifying Tasks

Append text to tasks:

```bash
td append 76 42 "+projectx"
td append 1 2 3 "some text to append"
```

Prepend text to tasks:

```bash
td prepend 76 42 "(A)"
```

Replace text in tasks:

```bash
td replace --ids 5 --from "@today" --to "@tomorrow"
td replace -i 5 -s "@today" -r "@tomorrow"
```

Set priority for tasks:

```bash
td priority A 1 2 3    # Set priority A for tasks 1, 2, 3
td pri B 5             # Alias
td priority - 1 2      # Remove priority from tasks 1, 2
```

Update time context for multiple tasks:

```bash
td update today 34 66    # Set tasks 34 and 66 to @today
td update nextweek 12    # Set task 12 to @nextweek
```

Kick tasks into the long grass — priority `(C)`, `@nextquarter`, and any
`due:` date removed (so `time-update` won't pull them back):

```bash
td lg 12 40
```

### Listing and Filtering Tasks

List all tasks:

```bash
td list
```

Filter by project:

```bash
td list +agtk
td list agtk  # + is optional for projects
```

Filter by context:

```bash
td list @today
td list today  # @ is optional for contexts
```

Filter by multiple terms:

```bash
td list today tomorrow
td list +work @urgent
```

Filter by priority range:

```bash
td list A-B     # priorities A and B
td list A-C     # priorities A, B, and C
```

### Inspecting a Single Task

`td list` answers "what is on the list?". `td task` answers "what became of
*that* one?" — every field td holds, including whether it has been completed.

```bash
td task 3                # by list number
td task ccrm:42          # by key:value tag
td task rent             # by a scrap of the text
td task ccrm:1 ccrm:2    # several at once
td task ccrm:42 --json   # for another program to read
```

It looks in `done.txt` as well as `todo.txt`, so a task that has been ticked
off and archived still answers. That is what makes a tag the right handle for
another tool to hold: list numbers are renumbered by every delete and every
archive, but a `key:value` tag stamped on the line survives both. A program
that adds its own tasks should stamp its own tag on them — `ccrm:42` — and ask
after them by that.

A selector that matches nothing is not an error: the JSON is an empty array,
so "no such task" is something the caller can act on rather than parse out of
stderr.

`td done` and `td rm` take the same handles, with one exception: **text is
refused**. Showing you the three tasks that match "rent" is helpful; completing
or deleting all three is not something reading the output undoes. So
`td done 3` and `td rm ccrm:42` work, and `td done rent` tells you to find the
id first. The rule lives in one place — `Selector::names_one` — so the commands
that change a task cannot drift apart about it.

The JSON carries both `description` and `text`. `description` is the line as
written, markup and all; `text` is what the task *says*, with `+project`,
`@context` and `key:value` taken off. A program keeping its own copy of a
task's title wants `text`, and should not re-implement the stripping — td is
what parsed the line.

## Time Context System

The tool manages time-based contexts automatically:

| Context | Description |
|---------|-------------|
| `@today` | Tasks for today |
| `@tomorrow` | Tasks for tomorrow |
| `@thisweek` | Tasks for this week |
| `@nextweek` | Tasks for next week |
| `@thismonth` | Tasks for this month |
| `@nextmonth` | Tasks for next month |
| `@thisquarter` | Tasks for this quarter |
| `@nextquarter` | Tasks for next quarter |

### Automatic Transitions

Run the update command to process automatic time context transitions:

```bash
td time-update
```

`time-update` handles two kinds of task differently:

**Tasks with a `due:` date** get their time context computed directly from the
due date (any existing time context is replaced). The nearest enclosing bucket
wins:

| Due date is… | Context |
|--------------|---------|
| today or overdue | `@today` |
| tomorrow | `@tomorrow` |
| later this calendar week | `@thisweek` |
| next calendar week | `@nextweek` |
| later this calendar month | `@thismonth` |
| next calendar month | `@nextmonth` |
| later this calendar quarter | `@thisquarter` |
| next calendar quarter | `@nextquarter` |
| beyond next quarter | *(left unchanged)* |

```bash
td add "File VAT return due:2026-07-31"
td time-update    # tags it @thismonth / @thisweek / @today as the date approaches
```

Calendar weeks run Monday–Sunday.

**Tasks without a `due:` date** follow the relative day-based transitions:

- **Daily (each morning)**: `@tomorrow` → `@today`
- **Friday morning**: `@thisweek` → `@today`
- **Monday morning**: `@nextweek` → `@thisweek`
- **Last week of month**: `@thismonth` → `@thisweek`
- **First of month**: `@nextmonth` → `@thismonth`
- **Last month of quarter**: `@thisquarter` → `@thismonth`
- **First of quarter**: `@nextquarter` → `@thisquarter`

### Manual Time Context Updates

Move tasks to a different time context:

```bash
td update nextweek 34 66    # Set tasks 34 and 66 to @nextweek
td update today 12          # Set task 12 to @today
```

## Configuration

By default, `td` looks for `todo.txt` in the current directory, then falls back to `~/todo.txt`.

You can specify a different file:

```bash
td -f /path/to/my/todo.txt list
td --file /path/to/my/todo.txt add "New task"
```

### Config File

Create a config file to set default options:

```bash
td config init              # Create config at ~/.config/td/config.toml
td config show              # Show current configuration
td config path              # Show config file path
```

Example config file (`~/.config/td/config.toml`):

```toml
todo_file = "~/todo.txt"
done_file = "~/done.txt"
color = true
date_on_add = true
auto_archive = false
```

## Shell Completions

Generate shell completions for your shell:

```bash
# Bash
td completions bash > ~/.local/share/bash-completion/completions/td

# Zsh
td completions zsh > ~/.zfunc/_td

# Fish
td completions fish > ~/.config/fish/completions/td.fish
```

## Todo.txt Format

This tool follows the [todo.txt format specification](https://github.com/todotxt/todo.txt):

```
(A) 2024-01-15 Call mom +family @phone
x 2024-01-14 2024-01-10 Completed task +project @context
```

### Format Rules

- **Priority**: `(A)` through `(Z)` at line start
- **Creation date**: `YYYY-MM-DD` after priority
- **Projects**: Prefixed with `+` (e.g., `+work`)
- **Contexts**: Prefixed with `@` (e.g., `@home`)
- **Key/value tags**: `key:value` (e.g., `due:2026-07-01`, `rec:+1m`)
- **Completion**: Line starts with `x ` followed by completion date

## Dependencies

- `clap` - Command-line argument parsing
- `chrono` - Date and time handling
- `regex` - Pattern matching for todo.txt parsing
- `colored` - Terminal output coloring
- `anyhow` / `thiserror` - Error handling
- `dirs` - Home directory detection
- `lazy_static` - Lazy regex initialization

## Development

```bash
# Run tests
cargo test

# Run with debug output
RUST_LOG=debug cargo run -- list

# Check formatting
cargo fmt --check

# Run linter
cargo clippy
```

## License

MIT License
