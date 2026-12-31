# Ignibyte Framework, for Codex

The rules are those Claude Code has, in the same files:

1. [CONSTITUTION.md](CONSTITUTION.md) is binding.
2. [CLAUDE.md](CLAUDE.md) says what this repository is, where it runs, its commands and its limits.
3. `docs/planning/handoff.md` is where a session starts, then `docs/planning/parity/START.md`. That
   folder is a git repository of its own, with no remote.
4. The pipeline's commands are plain Markdown: `.claude/commands/work.md`, `.claude/commands/pipeline/`
   and `.claude/commands/commit.md`. Read the one of your phase and follow it.
5. Who manages, who writes and who reviews is `docs/planning/parity/FOREMAN.md`. There is one writer at
   a time.

**Which gate a delivery needs** (§0). An ordinary feature takes `bin/gate.sh --feature`: lanes 1 to 17,
the cases its change affects, and the final content. The delivery that ends a roadmap section, one that
qualifies a release, and one in no section take `bin/gate.sh --diff`, all 21. `python3 -IB
docs/planning/parity/check.py --schedule` tells which is due. `--fast` and `--affected` authorize nothing.

No hook of this repository runs in Codex. `.claude/hooks/guard.py` holds Claude Code to the plan, the
receipt and the place of a push. In Codex, ask it by hand before each commit and each push, with the very
command you are about to run, and stop when it exits 2:

```bash
printf '%s' '{"tool_input":{"command":"git commit -F /whole/path/message.txt"}}' |
    CLAUDE_PROJECT_DIR=$PWD python3 .claude/hooks/guard.py pre-bash; echo "exit $?"
```

It answers a write in the same way: `pre-write`, with `{"tool_input":{"file_path":"/whole/path"}}`.

Never run two cargo commands at once, never kill cargo or a gate, and never touch another stack of this
server.
