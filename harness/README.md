# The harness

How new versions of Hovirka are built with several AI agents at once. The app doesn't need any of this.

- `features.json`: the tasks of the version in work, in waves, with what each has to achieve. `tasks/` says how, in Ukrainian.
- `design/`: the pictures and prototypes that were approved before the code was written.
- `harness.py`: gives each task a git worktree of its own, runs its acceptance tests (`src/accept/`), and merges what passes. `python harness/harness.py status` shows where things are.
- `viewer/`: a window that shows what the agents are doing.
- `done/`: the tasks of earlier versions. `reports/`: what was looked up before deciding, such as the words for the slang sets.

One agent plans, reviews and merges (`.claude/skills/build-features`), the others write one task each (`.claude/agents`). A person approves the design, tries the result, and decides about every release.

`CROSS/check.sh` in the tasks is a script outside this repository that type-checks the Rust code for macOS and Linux on Windows.
