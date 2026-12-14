#!/usr/bin/env python3
"""The guard: Claude Code's PreToolUse hooks for Ignibyte Framework.

    guard.py pre-write   (Write|Edit|NotebookEdit)  CONSTITUTION §3, §20
    guard.py pre-bash    (Bash)                     CONSTITUTION §0, §15

It reads the hook's JSON on stdin. It allows with exit 0, and refuses with
exit 2 and a reason on stderr, which Claude Code shows the agent. It fails
closed: a guard that cannot judge refuses. It is Python, not bash, because
Claude Code runs hooks under macOS's /bin/bash 3.2.

The gated paths are every path but UNGATED, the same set bin/fingerprint.sh
leaves out. The guard reads a command's text: a commit message goes in a
file (`git commit -F <file>`), never inline.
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
RECEIPT = "ignibyte-gate-receipt"
PASSED = re.compile(r"^status:\s*Phase [1-4] — \w+ PASS", re.MULTILINE)
PUSH_FORM = "git push --porcelain [-u] <remote> HEAD:<branch>"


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


def recipes_filled(text):
    """A `## Recipes` table with one row past its header that is not a placeholder."""
    match = re.search(r"^## Recipes\s*$(.*?)(?=^## |\Z)", text, re.MULTILINE | re.DOTALL)
    if not match:
        return False
    rows = [line for line in match.group(1).splitlines() if line.startswith("|")]
    for row in rows[2:]:
        cells = [cell.strip() for cell in row.strip("|").split("|")]
        if cells and cells[0] and not cells[0].startswith("<"):
            return True
    return False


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
    if not recipes_filled(text):
        refuse("§20", f"{specs[0].name} has no filled `## Recipes` row.")


def git(base, *args):
    done = subprocess.run(["git", *args], cwd=base, capture_output=True, text=True)
    if done.returncode != 0:
        refuse("§15", f"`git {' '.join(args)}` failed: {done.stderr.strip()}")
    return done.stdout.strip()


def fingerprint(base, *rev):
    done = subprocess.run(["/bin/bash", str(base / "bin/fingerprint.sh"), *rev],
                          cwd=base, capture_output=True, text=True)
    if done.returncode != 0:
        refuse("§0", f"bin/fingerprint.sh failed: {done.stderr.strip()}")
    return done.stdout.strip()


def receipt(base):
    git_dir = Path(git(base, "rev-parse", "--absolute-git-dir"))
    path = git_dir / RECEIPT
    if not path.is_file():
        refuse("§0", "no gate receipt. Run `bin/gate.sh --diff` (in the background) to green.")
    for line in path.read_text().splitlines():
        if line.startswith("fingerprint "):
            return line.split(" ", 1)[1].strip()
    refuse("§0", f"{path} holds no fingerprint line.")


def git_calls(command):
    """Each `git [-C <dir>] <verb> <args…>` in the command's simple commands."""
    try:
        lexer = shlex.shlex(command, posix=True, punctuation_chars=";&|()<>")
        lexer.whitespace_split = True
        words = list(lexer)
    except ValueError:
        if re.search(r"\bgit\b.*\b(commit|push)\b", command):
            refuse("§15", "the guard cannot read this command, and it may commit or push.")
        return []
    calls, current = [], []
    for word in words + [";"]:
        if word and set(word) <= set(";&|()<>"):
            if current:
                calls.append(current)
            current = []
        else:
            current.append(word)
    found = []
    for words in calls:
        for index, word in enumerate(words):
            if os.path.basename(word) == "git":
                rest = words[index + 1:]
                directory = None
                while rest and rest[0] == "-C" and len(rest) > 1:
                    directory, rest = rest[1], rest[2:]
                if rest:
                    found.append((directory, rest[0], rest[1:]))
                break
    return found


def planning(base, directory):
    if directory is None:
        return False
    path = Path(directory)
    if not path.is_absolute():
        path = base / path
    return Path(os.path.realpath(path)) == base / "docs/planning"


def pre_bash(event, base):
    command = (event.get("tool_input") or {}).get("command") or ""
    for directory, verb, args in git_calls(command):
        if verb not in ("commit", "push"):
            continue
        if planning(base, directory):
            continue  # the planning repository holds no gated path
        if directory is not None and Path(os.path.realpath(
                directory if os.path.isabs(directory) else base / directory)) != base:
            refuse("§15", f"`git -C {directory} {verb}` is not this repository's planning repository.")
        if verb == "commit":
            if any(arg in ("--amend",) for arg in args):
                refuse("§15", "no amend: a delivery is one new reviewed commit.")
            if receipt(base) != fingerprint(base):
                refuse("§0", "the tree differs from the gate receipt. Run `bin/gate.sh --diff` to green.")
        else:
            words = [arg for arg in args if arg not in ("-u", "--set-upstream")]
            if (len(words) != 3 or words[0] != "--porcelain"
                    or not re.fullmatch(r"HEAD:[A-Za-z0-9._/-]+", words[2])
                    or words[1].startswith("-")):
                refuse("§15", f"only `{PUSH_FORM}` is authorized.")
            if active_specs(base):
                refuse("§3", "a pipeline is still active: finish /pipeline:document first.")
            sealed = receipt(base)
            if fingerprint(base, "HEAD") != sealed:
                refuse("§0", "HEAD's gated content differs from the gate receipt.")
            if fingerprint(base) != sealed:
                refuse("§0", "the working tree has gated changes that are not committed.")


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
    main()
