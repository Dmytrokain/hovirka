"""The harness: gives each agent its own copy of the project, checks its work, and records progress for the viewer.

    python harness/harness.py status            where everything is
    python harness/harness.py start TASK        make the task's branch and folder
    python harness/harness.py check TASK        is it done? The only judge of that
    python harness/harness.py merge TASK        merge a task that passed its check
    python harness/harness.py check-base        the merged result: ordinary tests, and those of all merged tasks
    python harness/harness.py say "TEXT"        what the orchestrator is doing, for the viewer
    python harness/harness.py viewer            open the window with the progress

`features.json` says what is to be done, and no agent may change it. What was achieved is in `state/`, not in git.
"""

import fnmatch
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
STATE = HERE / "state"
TREES = ROOT / ".claude" / "worktrees"
# After this many failed checks in a row without a newly passed criterion, an agent stops and explains.
GIVE_UP = 3
# Three agents compile at the same time.
ENV = {**os.environ, "CARGO_BUILD_JOBS": str(max(2, (os.cpu_count() or 4) // 3)), "CARGO_TERM_COLOR": "never"}


def spec():
    return json.loads((HERE / "features.json").read_text(encoding="utf-8"))


def task(name):
    for t in spec()["tasks"]:
        if t["id"] == name:
            return t
    sys.exit(f"No task {name!r}. There are: {', '.join(t['id'] for t in spec()['tasks'])}")


def load(name):
    try:
        return json.loads((STATE / f"{name}.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def save(name, **changes):
    STATE.mkdir(exist_ok=True)
    s = {**load(name), **changes, "updated": time.time()}
    new = STATE / f"{name}.{os.getpid()}.new"
    new.write_text(json.dumps(s, ensure_ascii=False, indent=1), encoding="utf-8")
    for _ in range(50):
        try:
            os.replace(new, STATE / f"{name}.json")
            return
        except PermissionError:  # the viewer is just reading it
            time.sleep(0.02)
    new.unlink(missing_ok=True)


def event(who, text):
    STATE.mkdir(exist_ok=True)
    with open(STATE / "events.jsonl", "a", encoding="utf-8") as f:
        f.write(json.dumps({"at": time.time(), "who": who, "text": text}, ensure_ascii=False) + "\n")


def git(*args, cwd=ROOT, check=True):
    r = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if check and r.returncode:
        sys.exit(f"git {' '.join(args)}:\n{r.stdout}{r.stderr}")
    return r.stdout.strip()


def owned(t, path):
    return any(fnmatch.fnmatchcase(path, g) for g in t["files"])


def changed(t, tree):
    """Everything that differs from where the branch started, committed or not."""
    start = git("merge-base", spec()["base"], "HEAD", cwd=tree)
    files = git("-c", "core.quotepath=off", "diff", "--name-only", start, cwd=tree).splitlines()
    return sorted({*files, *git("-c", "core.quotepath=off", "ls-files", "--others", "--exclude-standard", cwd=tree).splitlines()})


# ---- checking

def cargo(tree, log, *args):
    r = subprocess.run(["cargo", *args], cwd=tree, env=ENV, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    with open(log, "a", encoding="utf-8") as f:
        f.write(f"\n$ cargo {' '.join(args)}\n{r.stdout}")
    return r.returncode, r.stdout


def results(out):
    return {m[1]: m[2] == "ok" for m in re.finditer(r"^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED)", out, re.M)}


def why(out, names):
    """The first lines of each failure, as the whole output would only fill the agent's memory."""
    lines = []
    for n in names:
        m = re.search(rf"^---- {re.escape(n)} stdout ----\n(.*?)(?=^---- |^failures:|\Z)", out, re.M | re.S)
        text = [l for l in (m[1] if m else "").splitlines() if l.strip() and "RUST_BACKTRACE" not in l]
        lines += [f"  {n}", *(f"      {l[:220]}" for l in text[:6])]
    return lines


def test(tree, log):
    """(does it build, ordinary tests, acceptance tests, output of both)"""
    code, out = cargo(tree, log, "test", "--release", "--locked", "--no-run")
    if code:
        errors = re.findall(r"^error.*?(?=^\S|\Z)", out, re.M | re.S)
        return False, {}, {}, "\n".join(e.rstrip() for e in errors)[:3500] or out[-3500:]
    # Already built, and they don't depend on each other.
    run = lambda *a: subprocess.Popen(["cargo", "test", "--release", "--locked", *a], cwd=tree, env=ENV, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
    both = [run(), run("accept::", "--", "--include-ignored")]
    outs = [p.communicate()[0] for p in both]
    with open(log, "a", encoding="utf-8") as f:
        f.write("\n".join(outs))
    normal = results(outs[0])
    if both[0].returncode and all(normal.values()):
        return False, normal, {}, "The tests stopped before the end:\n" + outs[0][-2000:]
    return True, normal, results(outs[1]), "\n".join(outs)


def cmd_check(name):
    t, tree, before = task(name), TREES / name, load(name)
    if not tree.exists():
        sys.exit(f"First: python harness/harness.py start {name}")
    save(name, phase="checking", activity="перевірка")
    STATE.mkdir(exist_ok=True)
    log = STATE / f"{name}.log"
    log.write_text("", encoding="utf-8")
    problems, passed = [], {}
    files = changed(t, tree)
    foreign = [f for f in files if not owned(t, f)]
    if foreign:
        problems.append("Changed files that belong to someone else (undo it, and tell the orchestrator what you need):\n  " + "\n  ".join(foreign))
    if any("test" in c for c in t["criteria"]):
        built, normal, accept, out = test(tree, log)
        if not built:
            problems.append("It doesn't build or run:\n" + out)
        else:
            bad = [n for n, ok in normal.items() if not ok]
            if bad:
                problems.append("Ordinary tests that fail:\n" + "\n".join(why(out, bad)))
            for c in t["criteria"]:
                if "test" in c:
                    passed[c["test"]] = accept.get(c["test"], False)
            open_ = [n for n, ok in passed.items() if not ok]
            if open_:
                problems.append("Criteria not met yet:\n" + "\n".join(why(out, open_)))
            if not problems:
                # The app itself, as the tests are built differently.
                code, out = cargo(tree, log, "build", "--release", "--locked")
                if code:
                    problems.append("The app doesn't build:\n" + out[-3000:])
                found = re.findall(r"^warning: (?!`)(.*)\n\s+--> (src[^:]*)(.*)", out, re.M)
                ours = [(w, f + at) for w, f, at in found if owned(t, f.replace("\\", "/"))]
                if ours:
                    problems.append("Compiler warnings:\n  " + "\n  ".join(f"{w} ({at})" for w, at in ours))
    for c in t["criteria"]:
        if "file" in c:
            p = tree / c["file"]
            passed[c["file"]] = p.exists() and len(p.read_text(encoding="utf-8")) > 1500
            if not passed[c["file"]]:
                problems.append(f"{c['file']} is missing or nearly empty.")
    if not problems and git("status", "--porcelain", cwd=tree):
        problems.append("Everything passes. Commit it, and check again.")
    n = sum(passed.values())
    progress = n > before.get("best", -1)
    failed = 0 if not problems or progress else before.get("failed", 0) + 1
    stuck = failed >= GIVE_UP
    save(name, passed=passed, best=max(n, before.get("best", -1)), failed=failed, checks=before.get("checks", 0) + 1, files=files,
         commit="" if problems else git("rev-parse", "HEAD", cwd=tree), problem=problems[0][:600] if problems else "",
         phase="stuck" if stuck else "working" if problems else "review", activity="")
    event(name, f"перевірка: {n} з {len(passed)}" + (", готово до рев'ю" if not problems else ", потрібна допомога" if stuck else ""))
    print(f"{name}: {n} of {len(passed)} criteria pass. Full log: {log}")
    if problems:
        print("\n" + "\n\n".join(problems))
        if stuck:
            print(f"\nSTOP: {failed} checks in a row without progress. Don't try again. Report what you tried and what is in the way.")
        sys.exit(1)
    print("DONE. Report to the orchestrator.")


# ---- the orchestrator's commands

def cmd_start(name):
    t, tree = task(name), TREES / name
    base = spec()["base"]
    # An experiment stays on its branch, so nothing waits for it.
    waiting = [x["id"] for x in spec()["tasks"] if x["wave"] < t["wave"] and x["agent"] == "builder" and not x.get("experiment") and load(x["id"]).get("phase") != "merged"]
    if waiting:
        sys.exit(f"{name} is in wave {t['wave']}, and these aren't merged yet: {', '.join(waiting)}")
    if tree.exists():
        print(f"Already there: {tree}")
        return
    git("worktree", "add", str(tree), "-b", f"agent/{name}", base)
    save(name, phase="working", activity="", passed={}, failed=0, best=-1, checks=0, tools=0, agent="", started=time.time(), problem="", commit="")
    event("orchestrator", f"запускаю «{t['title']}»")
    print(f"Folder: {tree}\nBranch: agent/{name}\nTask: harness/tasks/{name}.md")


def on_base():
    base = spec()["base"]
    if git("branch", "--show-current") != base:
        sys.exit(f"The main folder must be on {base}.")
    if git("status", "--porcelain", "--untracked-files=no"):
        sys.exit("The main folder has uncommitted changes.")


def cmd_merge(name):
    t, tree, s = task(name), TREES / name, load(name)
    on_base()
    if s.get("phase") != "review" or git("rev-parse", "HEAD", cwd=tree) != s.get("commit") or git("status", "--porcelain", cwd=tree):
        sys.exit(f"{name} hasn't passed a check in its present state: python harness/harness.py check {name}")
    r = subprocess.run(["git", "merge", "--no-ff", f"agent/{name}", "-m", f"Merge {name}: {t['title']}"], cwd=ROOT)
    if r.returncode:
        sys.exit("Conflict. Resolve it, or: git merge --abort")
    save(name, phase="merged", activity="")
    event("orchestrator", f"«{t['title']}» влито")
    print("Merged. Now: python harness/harness.py check-base")


def cmd_check_base():
    save("orchestrator", activity="перевіряю спільний результат")
    log = STATE / "base.log"
    log.write_text("", encoding="utf-8")
    built, normal, accept, out = test(ROOT, log)
    want = [c["test"] for t in spec()["tasks"] if load(t["id"]).get("phase") == "merged" for c in t["criteria"] if "test" in c]
    bad = [n for n, ok in normal.items() if not ok] + [n for n in want if not accept.get(n)]
    ok = built and not bad
    save("orchestrator", activity="", base_ok=ok)
    event("orchestrator", "спільний результат: " + ("усе працює" if ok else "є помилки"))
    print(f"Ordinary: {sum(normal.values())} of {len(normal)}. Criteria of merged tasks: {sum(bool(accept.get(n)) for n in want)} of {len(want)}. Log: {log}")
    if not ok:
        sys.exit(out if not built else "\n".join(why(out, bad)))


def cmd_say(*words):
    save("orchestrator", activity=" ".join(words))
    event("orchestrator", " ".join(words))


def cmd_status():
    for t in spec()["tasks"]:
        s = load(t["id"])
        auto = [c.get("test") or c["file"] for c in t["criteria"] if "manual" not in c]
        n = sum(bool(s.get("passed", {}).get(c)) for c in auto)
        print(f"wave {t['wave']}  {t['id']:<10} {s.get('phase', 'waiting'):<9} {n}/{len(auto)}  checks {s.get('checks', 0)}  {s.get('activity', '')}")


def cmd_viewer():
    d = HERE / "viewer"
    target = ROOT / "target" / "viewer"
    r = subprocess.run(["cargo", "build", "--release", "--locked", "--quiet", "--manifest-path", str(d / "Cargo.toml"), "--target-dir", str(target)])
    if r.returncode:
        sys.exit("The viewer doesn't build.")
    exe = target / "release" / ("harness-viewer.exe" if os.name == "nt" else "harness-viewer")
    flags = {"creationflags": 0x8 | 0x200} if os.name == "nt" else {"start_new_session": True}  # outlives this command
    p = subprocess.Popen([str(exe), str(HERE)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **flags)
    print(f"Opened, process {p.pid}")


# ---- hooks of the agents (.claude/agents): Claude Code runs these before and after each of their tool calls

PATH = re.compile(r"worktrees[\\/]+([a-z]+)(?:[\\/]+([^\s\"']*))?")


def bound(agent):
    """The task this agent has been working on."""
    for t in spec()["tasks"]:
        if agent and load(t["id"]).get("agent") == agent:
            return t["id"]


def touched(call):
    """The task and the file inside it that a tool call is about."""
    i = call.get("tool_input", {})
    text = str(i.get("file_path") or i.get("path") or i.get("command") or "")
    m = PATH.search(text)
    if m:
        return m[1], (m[2] or "").replace("\\", "/")
    m = re.search(r"harness\.py\S*\s+check\s+([a-z]+)", text)
    return (m[1], "") if m else (None, "")


def deny(reason):
    print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}}))


def cmd_hook_guard():
    """Stops honest mistakes. It isn't a sandbox: `check` looks at what was really changed."""
    call = json.load(sys.stdin)
    tool, i = call.get("tool_name"), call.get("tool_input", {})
    if tool in ("Bash", "PowerShell"):
        c = i.get("command", "")
        for pattern, reason in [
            (r"\bgit\b[^|;&\n]*\b(push|worktree|merge|rebase|switch)\b", "Only the orchestrator does this."),
            (r"\bgh\b\s+\w", "Agents don't touch GitHub."),
            (r"hovirka(\.exe)?\"?\s+--type|cargo run", "This would type into the user's programs. Use the tests."),
        ]:
            if re.search(pattern, c):
                return deny(reason)
    elif tool in ("Edit", "Write", "NotebookEdit"):
        name, path = touched(call)
        mine = bound(call.get("agent_id"))
        t = next((t for t in spec()["tasks"] if t["id"] == name), None)
        if not t or (mine and mine != name):
            return deny(f"Work only in your own folder: {TREES / (mine or 'YOUR-TASK')}")
        if ".." in path or not owned(t, path):
            return deny(f"{path} isn't yours. Yours are: {', '.join(t['files'])}. If you need a change there, say so in your report.")


def cmd_hook_log():
    call = json.load(sys.stdin)
    agent = call.get("agent_id", "")
    name, path = touched(call)
    name = bound(agent) or name
    if name not in {t["id"] for t in spec()["tasks"]}:
        return
    tool = call.get("tool_name", "")
    what = {"Edit": "редагує", "Write": "пише", "Read": "читає", "Grep": "шукає", "Glob": "шукає", "WebSearch": "шукає в інтернеті"}.get(tool, "працює")
    s = load(name)
    save(name, agent=agent, tools=s.get("tools", 0) + 1, activity=f"{what} {path}".strip() if tool not in ("Bash", "PowerShell") else "виконує команду", running=True)


def cmd_hook_stop():
    call = json.load(sys.stdin)
    name = bound(call.get("agent_id"))
    if name:
        save(name, running=False, activity="")
        event(name, "агент закінчив і звітує")


if __name__ == "__main__":
    for stream in (sys.stdin, sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    command = globals().get("cmd_" + (sys.argv[1] if len(sys.argv) > 1 else "status").replace("-", "_"))
    if not command:
        sys.exit(__doc__)
    command(*sys.argv[2:])
