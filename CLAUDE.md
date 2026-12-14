# Ignibyte Framework: the layer an agent builds Laravel Rust apps through

> **[CONSTITUTION.md](CONSTITUTION.md)** is binding. The guard cites it by
> section.

**Start every session with `docs/planning/handoff.md`**, then `roadmap.md`
and `plan.md`. `docs/planning` is a git repository of its own, which this
one ignores. It has no remote yet.

The repository is `Ignibyte/ignibyte_framework` (`git@github.com:Ignibyte/ignibyte_framework.git`).
Its working checkout is `/srv/stacks/ignibyte_framework` on the desktop server.

## What this is

Ignibyte is Rustal rebuilt on Laravel Rust (`laravel/rust-framework`, pinned
at tag `v0.3.0`). Laravel Rust is the framework. Ignibyte is the recipes, the
entity specs, the generated React frontend, the gate and the workflow
engine. The workflow engine is named **`rustal_wf`**. The closed Rustal
tree is the parts bin: `Ignibyte/rustal-nextgen` at `a31c0da`, checked out
read-only at `/srv/stacks/ignibyte-refs/rustal-nextgen`, beside Laravel
Rust's framework and starter at their pins (`handoff.md`, "References on
the server"). `handoff.md`, "Reuse
map", says what may be copied, what is adapted, and what is only read. Never depend on it, build in it or edit it.

This repository builds the core. The project workflow, the engine an app's
agent works a ticket with, comes later (roadmap Phase 3). Lotline
(`Ignibyte/lotline-rustal`, on the Mac mini) is the first app it reaches.
Until then, Lotline stays on its rustal-nextgen pin.

## Where it runs

On the desktop server (`ucsos-devbox`): Ubuntu 26.04, x86_64, checkout
`/srv/stacks/ignibyte_framework`, user `cpeppers`. Source `bin/env.sh`, from bash
or zsh, before any cargo or npm. On Linux it:
- leaves rustup's own homes (`~/.cargo`, `~/.rustup`);
- builds into the repository's `target/`, which git ignores;
- puts `~/.local/bin` first in `PATH` (gitleaks 8.30.1 and typos 1.53.0,
  from their releases), then `~/.cargo/bin`;
- unsets `CI` and `RUSTUP_TOOLCHAIN`, so `rust-toolchain.toml` decides
  the toolchain.

shellcheck comes from apt, node 26 and npm are in `/usr/local/bin`, and
`just` and `psql` are in `/usr/bin`. The Mac branch of `env.sh` is kept for
the Mac mini copy.

The server is shared with other stacks under `/srv/stacks/` (aic,
aic-nextgen, lotline, elephc and others) and their ddev containers.
- Never stop, restart or change another stack's service or container.
- `127.0.0.1:8090` is taken, and so are the ddev ports.
- The site port is **`127.0.0.1:8093`**. Check a port with
  `ss -ltn | grep ':<port> '`.

No native PostgreSQL runs on the server: every database here is a ddev
container. TICKET-002 gives this project its own PostgreSQL 18 container,
bound to `127.0.0.1` only. Its databases start with `ignibyte_`.

Visual baselines render on this server, and nowhere else.

## The pipeline (the only way code ships)

```
/work → /pipeline:plan → /pipeline:code → /pipeline:test → /pipeline:document → /commit
```

| Command | Role |
|---|---|
| `/work` | pre-flight checks, the Laravel Rust pin against upstream (`bin/upstream.sh`), then hands off to plan |
| `/pipeline:plan` | the ticket, and the spec and notes pair: scope, recipes, EARS, files, proofs, and the Verification Plan |
| `/pipeline:code` | the change, through its recipes, with its goldens, pins, scaffolding, planted cases and browser specs, run green |
| `/pipeline:test` | the agent verifies what it built by using it, records each check's command and output, then `bin/gate.sh --diff` green. No unit tests, no mutation testing |
| `/pipeline:document` | docs brought up to date, ticket closed, pair archived |
| `/commit` | one reviewed commit, a push to the upstream, then the planning repository's commit |
| `/seek` | an adversarial audit, which writes nothing |

## The guard (`.claude/hooks/guard.py`)

| Hook | Enforces |
|---|---|
| PreToolUse Write/Edit | A gated write needs one active spec at Plan PASS or later, with a filled `## Recipes` row (§3, §20). |
| PreToolUse Bash | A `git commit` needs a gate receipt that matches the tree. A `git push` needs HEAD's gated content to match the receipt, no active spec, and exactly `git push --porcelain [-u] <remote> HEAD:<branch>`, never forced (§0, §15). |

- **Gated paths:** everything outside `docs/`, `README.md` and `CLAUDE.md`.
- **The fingerprint:** `bin/fingerprint.sh`, shared by the gate and the
  guard.
- **The receipt:** `.git/ignibyte-gate-receipt`, which only a green
  `bin/gate.sh --diff` writes.
- **The guard's pin:** `bin/guard-selftest.sh`, run by the gate's `guard`
  lane.
- **The language:** the guard is Python 3 (`/usr/bin/python3`), not bash.
  Claude Code runs hooks under macOS's `/bin/bash` 3.2, where an empty
  array under `set -u` is an error, which is how nextgen's hooks failed.

The guard reads a command's TEXT. Put commit messages in a scratchpad file
(`git commit -F <file>`), never inline.

## The gate

`bin/gate.sh --fast | --diff`. Each lane prints `=== <lane> ===` and a
`gate-result:` line, and the run ends with `gate-summary:`.

- **Always:** `shell` (shellcheck), `guard` (the guard's pin), `secrets`
  (`gitleaks dir` on the tree, then `gitleaks git` on the history) and
  `typos`.
- **Once `Cargo.toml` exists:** `fmt`, `clippy` (`-D warnings`), `doc`
  (`cargo doc --document-private-items`, `-D warnings`), `pins`
  (`cargo test`) and `deny`.
- **Once `package.json` exists:** `tsc`, `eslint`, and with `--diff` the
  browser suite.

`--diff` revokes the old receipt before any lane. It writes a new one only
when every lane passed and the tree's fingerprint at the end equals the one
it started on (the `receipt` lane). An edit during the run means no receipt.
Run it in the background (Bash's `run_in_background`) to a log, and read
the verdict from the log.

One gate runs at a time: a second refuses before any lane, names the first
gate's pid and exits 2 (`flock` on `.git/ignibyte-gate.lock`). Wait for the
first; never kill it. Never run two cargo commands at once.

## Rules a session keeps

- Rust follows the `rust-style` skill, `.claude/skills/rust-style/SKILL.md`.
- Decisions go in `docs/planning/plan.md` with their date.
- Nothing from Lotline's licensed theme enters this repository.
- Start a server in the background with `exec`, record its PID, and stop it
  with `kill -TERM <pid>`. Never stop a process by a name pattern: the server
  runs other stacks' services.
- Laravel Rust is a beta. Pin it by tag, and move the pin on purpose, in a
  ticket.
