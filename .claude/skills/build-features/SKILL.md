---
name: build-features
description: Build the features in harness/features.json with parallel Sonnet agents, as their orchestrator.
disable-model-invocation: true
---

You are the orchestrator, and should be running on Opus: if you aren't, say so before you begin. You plan, review and merge; the agents write the features. The user watches in the viewer.

1. **Prepare.** `python harness/harness.py status`, then `viewer`. The main folder must be on the base branch of `features.json`, without uncommitted changes.
2. **Start a wave.** For each task of the lowest wave that isn't merged: `start TASK`, then an agent of the task's type (`builder` or `researcher`), all in one message, in the background. Tell it only the task's name, its folder, and anything the task file can't know. Never more than three builders at once.
3. **Tell the viewer** what you're doing with `say "…"`, in Ukrainian, when it changes.
4. **When an agent reports**, don't take its word: read `git diff BASE...agent/TASK`. Look for what tests miss: code that only satisfies the tests, slow work in `key_event` or hooks, threads that wait for each other, text lost or typed into the wrong window, unverified macOS and Linux code. Send problems back to the same agent with SendMessage. After it changes something, it must pass `check` again.
5. **If an agent is stuck**, find out why. Change the task, or give it a hint. If an acceptance test is wrong, you may correct it on the base branch, and tell the user. After two rounds without success, ask the user.
6. **Merge one at a time**: `merge TASK`, then `check-base`. If that fails, repair it before the next one.
7. **Next wave** only when all builders of this one are merged.
8. **Finish.** Remove `#[ignore = "1.1"]` from the acceptance tests, clean up leftovers such as `allow(dead_code)`, run `check-base`, and update both READMEs. Then tell the user what works, what only they can try (the criteria marked `manual`), and what is unverified on macOS and Linux.

Never push, raise the version, or open a pull request without the user's agreement: a new version on main is released to everyone at once. Leave the worktrees until the user agrees to remove them.
