#!/usr/bin/env python3
"""The guard: Claude Code's PreToolUse hooks for Ignibyte Framework.

    guard.py pre-write   (Write|Edit|NotebookEdit)  CONSTITUTION §3, §20
    guard.py pre-bash    (Bash)                     CONSTITUTION §0, §15

It reads the hook's JSON on stdin. It allows with exit 0, and refuses with
exit 2 and a reason on stderr, which Claude Code shows the agent. It fails
closed: a guard that cannot judge refuses. It is Python, not bash, because
Claude Code runs hooks under macOS's /bin/bash 3.2.

What a gate's receipt is enough for is judged by bin/delivery.py, which the gate
writes it with: a full one for any delivery, a feature's for that delivery alone.
Both are held to the tree, to what is staged, to the commit they were run on and to
the place of the push.

The gated paths are every path but UNGATED, the same set bin/fingerprint.sh
leaves out. The guard reads a command's text: a commit message goes in a
file (`git commit -F <file>`), never inline.

A delivery is one ticket, or a feature of several (§3). The guard holds the
shape of a feature's pair: its members once, in order, begun by the ticket the
pair is named for. Whether the board allows the group is judged in planning.

Under §3 the confirmed plan permits work through Document. Intermediate
phase transitions belong in the active pair. The delivery reviewer checks
the evidence once before commit. The guard still checks the active spec,
recipe row, gated fingerprints and push restrictions at their usual points.
"""

import json
import os
import re
import shlex
import subprocess
import sys
from pathlib import Path

UNGATED_DIRS = ("docs/",)
UNGATED_FILES = ("README.md", "CLAUDE.md")
PASSED = re.compile(r"^status:\s*Phase [1-4] — \w+ PASS", re.MULTILINE)
BREAKS = ";&|()<>`\n"
SHELLS = {"sh", "bash", "dash", "zsh", "ksh", "eval"}
# git's own options that take the next word as their value.
VALUED = {"-C", "-c", "--config-env", "--git-dir", "--work-tree", "--namespace",
          "--exec-path", "--super-prefix", "--attr-source"}
PUSHES = ".claude/hooks/pushes.json"
PUSH_FORM = "git push --porcelain [-u] <remote> HEAD:<branch>"
COMMIT_FORM = "git commit -F <file>"
# What git may do before a commit in the same command: these stage nothing.
READS = {"status", "diff", "log", "show", "rev-parse", "ls-files", "ls-tree", "ls-remote"}


def refuse(section, reason):
    print(f"BLOCKED (CONSTITUTION {section}) — {reason}", file=sys.stderr)
    sys.exit(2)


def root():
    project = os.environ.get("CLAUDE_PROJECT_DIR")
    if not project:
        refuse("§15", "CLAUDE_PROJECT_DIR is not set, so the guard cannot judge.")
    return Path(project).resolve()


def gated(rel):
    return not (rel.startswith(UNGATED_DIRS) or rel in UNGATED_FILES)


def active_specs(base):
    folder = base / "docs/planning/pipeline/active"
    return sorted(folder.glob("*.spec.md")) if folder.is_dir() else []


def table(text, heading):
    """The rows of the table under a heading, past its header, each a list of cells."""
    match = re.search(rf"^## {heading}\s*$(.*?)(?=^## |\Z)", text, re.MULTILINE | re.DOTALL)
    lines = match.group(1).splitlines() if match else []
    rows = [line for line in lines if line.startswith("|")]
    return [[cell.strip() for cell in row.strip("|").split("|")] for row in rows[2:]]


def recipes_filled(text):
    """A `## Recipes` table with one row past its header that is not a placeholder."""
    return any(cells[0] and not cells[0].startswith("<") for cells in table(text, "Recipes"))


def feature_fault(text):
    """What is wrong with how a pair names the tickets of a feature. None for
    one that names none: it is of one ticket."""
    front = re.match(r"---\n(.*?)\n---\s*\n", text, re.DOTALL)
    said = front.group(1).splitlines() if front else []
    given = {key: [line.split(":", 1)[1].strip() for line in said if line.startswith(key + ":")]
             for key in ("ticket", "tickets", "split")}
    rows = [cells[0] for cells in table(text, "Members")]
    if not given["tickets"] and not given["split"]:
        return "`## Members` stands with no `tickets:` in the front matter" if rows else None
    lists = {}
    for key in ("tickets", "split"):
        one = r"TICKET-\d+"
        if len(given[key]) > 1 or any(not re.fullmatch(rf"\[{one}(, {one})*\]", value) for value in given[key]):
            return f"`{key}:` is not one list like `[TICKET-901, TICKET-902]`"
        lists[key] = re.findall(one, "".join(given[key]))
    members, left = lists["tickets"], lists["split"]
    if not members:
        return "`split:` stands with no `tickets:`"
    if given["ticket"] != members[:1]:
        return "`tickets:` does not begin with the pair's own `ticket:`"
    if len(set(members + left)) != len(members + left):
        return "a ticket is named twice"
    if rows != members + left:
        return "`## Members` has not one row for each ticket, in the same order"
    return None


def pre_write(event, base):
    tool_input = event.get("tool_input") or {}
    target = tool_input.get("file_path") or tool_input.get("notebook_path")
    if not target:
        refuse("§3", "the write names no path.")
    path = Path(target)
    if not path.is_absolute():
        path = base / path
    path = Path(os.path.realpath(path))
    try:
        rel = path.relative_to(base).as_posix()
    except ValueError:
        return  # outside the repository: not this guard's
    if not gated(rel):
        return
    specs = active_specs(base)
    if len(specs) != 1:
        refuse("§3", f"`{rel}` is gated, and a gated write needs exactly one active spec "
                     f"in docs/planning/pipeline/active/ (found {len(specs)}). Run /work.")
    text = specs[0].read_text()
    if not PASSED.search(text):
        refuse("§3", f"`{rel}` is gated, and {specs[0].name} is not past `Phase 1 — Plan PASS`.")
    fault = feature_fault(text)
    if fault:
        refuse("§3", f"{specs[0].name}: {fault}.")
    if not recipes_filled(text):
        refuse("§20", f"{specs[0].name} has no filled `## Recipes` row.")


def git(base, *args):
    done = subprocess.run(["git", *args], cwd=base, capture_output=True, text=True)
    if done.returncode != 0:
        refuse("§15", f"`git {' '.join(args)}` failed: {done.stderr.strip()}")
    return done.stdout.strip()


def judged(base, *args):
    """Asks bin/delivery.py whether the gate's receipt is enough for this."""
    done = subprocess.run([sys.executable, "-IB", str(base / "bin/delivery.py"), *args],
                          cwd=base, capture_output=True, text=True)
    if done.returncode != 0:
        section, _, why = done.stderr.strip().partition("\t")
        refuse(section if why else "§0", why or f"bin/delivery.py failed: {section}")


def message(args):
    """The file of a commit's message, in the one form allowed. Any path or other
    option would commit something else than what is staged."""
    words = [arg for arg in args if arg not in ("-q", "--quiet")]
    if len(words) == 2 and words[0] in ("-F", "--file") and not words[1].startswith("-"):
        return words[1]
    if len(words) == 1 and words[0].startswith("--file=") and words[0] != "--file=":
        return words[0].removeprefix("--file=")
    refuse("§15", f"only `{COMMIT_FORM}` is authorized: what is staged, with its message in a file.")


def push_form(args):
    """The remote and the branch of a push in the one form allowed."""
    words = [arg for arg in args if arg not in ("-u", "--set-upstream")]
    if (len(words) != 3 or words[0] != "--porcelain"
            or not re.fullmatch(r"HEAD:[A-Za-z0-9._/-]+", words[2])
            or words[1].startswith("-")):
        refuse("§15", f"only `{PUSH_FORM}` is authorized.")
    return words[1], words[2].removeprefix("HEAD:")


def destination(base, name, place, args):
    """The remote and the branch of a push, held to the one address and the one
    branch that the list has for the repository, by its `name` there."""
    path = base / PUSHES
    listed = json.loads(path.read_text()) if path.is_file() else {}
    allowed = listed.get(name)
    if allowed is None:
        refuse("§15", f"{place} is not a repository this one may push ({PUSHES}).")
    remote, branch = push_form(args)
    if branch != allowed["branch"]:
        refuse("§15", f"{place} is pushed to `{allowed['branch']}` alone.")
    if git(place, "remote", "get-url", "--push", "--all", remote) != allowed["address"]:
        refuse("§15", f"`{remote}` of {place} is not {allowed['address']}.")
    return remote, branch


def push_elsewhere(base, place, args):
    """Judges a push of another repository: one the list names, from its one
    branch to its one address, with nothing left uncommitted."""
    _, branch = destination(base, str(place), place, args)
    if git(place, "rev-parse", "--show-toplevel") != str(place):
        refuse("§15", f"{place} is not the top of a repository.")
    if git(place, "symbolic-ref", "--short", "HEAD") != branch:
        refuse("§15", f"{place} is not on its branch `{branch}`.")
    if git(place, "status", "--porcelain"):
        refuse("§0", f"{place} has changes that are not committed.")


def started(event, base):
    """The repository a command begins in, as git has it; the folder itself
    when it is in none."""
    given = event.get("cwd")
    if not given:
        return base
    done = subprocess.run(["git", "-C", given, "rev-parse", "--show-toplevel"],
                          capture_output=True, text=True)
    top = done.stdout.strip() if done.returncode == 0 else given
    return Path(os.path.realpath(top))


def tokens(command):
    """The command's words. A run of `;&|()<>`, a backtick or a new line is a
    word of its own, and parts one simple command from the next. A `#` hides
    nothing: what follows one is judged too."""
    command = command.replace("\\\n", " ")
    lexer = shlex.shlex(command, posix=True, punctuation_chars=BREAKS)
    lexer.whitespace = " \t\r"
    lexer.whitespace_split = True
    lexer.commenters = ""
    return list(lexer)


def git_calls(command):
    """Each call of git in the command: its `-C` folders, its verb, the verb's
    arguments, and what else was said before the verb."""
    try:
        words = tokens(command)
    except ValueError:
        if re.search(r"\bgit\b.*\b(commit|push)\b", command):
            refuse("§15", "the guard cannot read this command, and it may commit or push.")
        return []
    calls, current = [], []
    for word in words + [";"]:
        if word and set(word) <= set(BREAKS):
            if current:
                calls.append(current)
            current = []
        else:
            current.append(word)
    found = []
    for words in calls:
        names = {os.path.basename(word) for word in words}
        for word in words:
            # A shell's argument, or a substitution in quotes, is a command.
            if (names & SHELLS and " " in word) or "$(" in word or "`" in word:
                found += git_calls(word)
        for index, word in enumerate(words):
            if os.path.basename(word) != "git":
                continue
            extra = [given for given in words[:index] if given.startswith("GIT_")]
            rest, folders = words[index + 1:], []
            while rest and rest[0].startswith("-"):
                option, rest = rest[0], rest[1:]
                value = rest[:1] if option in VALUED else []
                rest = rest[len(value):]
                if option == "-C":
                    folders += value
                elif option != "--no-pager":
                    extra.append(" ".join([option, *value]))
            if rest:
                found.append((folders, rest[0], rest[1:], extra))
            break
    return found


def pre_bash(event, base):
    command = (event.get("tool_input") or {}).get("command") or ""
    start = started(event, base)
    moving = None  # what git did to this repository before, in the same command
    for folders, verb, args, extra in git_calls(command):
        if any("alias." in given for given in extra):
            refuse("§15", "an alias hides the verb from the guard.")
        if verb not in ("commit", "push"):
            if verb not in READS and Path(os.path.realpath(start.joinpath(*folders))) == base:
                moving = verb
            continue
        if extra:
            refuse("§15", f"`{extra[0]}` before `git {verb}`: no option but `-C` and "
                          "`--no-pager`, and no `GIT_` variable.")
        if verb == "push" and re.search(r"(^|[^\w./-])(cd|pushd|popd)([^\w./-]|$)", command):
            refuse("§15", "a push is a command of its own: name the repository with `-C`, not `cd`.")
        place = Path(os.path.realpath(start.joinpath(*folders)))
        if place == base / "docs/planning":
            continue  # the planning repository holds no gated path
        if place != base and verb == "push":
            push_elsewhere(base, place, args)
            continue
        if place != base:
            refuse("§15", f"`git -C {place} {verb}` is not this repository's planning repository.")
        if moving:
            refuse("§15", f"`git {moving}` and then `git {verb}` in one command: the second would be judged "
                          "before the first is done. Make each a command of its own.")
        if verb == "commit":
            if any(arg.startswith("--am") for arg in args):  # git takes a prefix
                refuse("§15", "no amend: a delivery is one new reviewed commit.")
            judged(base, "commit", message(args))
            moving = verb
        else:
            remote, branch = destination(base, ".", base, args)
            if active_specs(base):
                refuse("§3", "a pipeline is still active: finish /pipeline:document first.")
            judged(base, "push", remote, branch)


def main():
    if len(sys.argv) != 2 or sys.argv[1] not in ("pre-write", "pre-bash"):
        refuse("§15", "usage: guard.py pre-write|pre-bash")
    try:
        event = json.load(sys.stdin)
    except json.JSONDecodeError:
        refuse("§15", "the hook's input is not JSON.")
    base = root()
    if sys.argv[1] == "pre-write":
        pre_write(event, base)
    else:
        pre_bash(event, base)
    sys.exit(0)


if __name__ == "__main__":
    try:
        main()
    except Exception as fault:  # any other exit code than 2 lets the call through
        refuse("§15", f"the guard failed, so it cannot judge: {fault!r}")
