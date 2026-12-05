# Ignibyte Core: the layer an agent builds Laravel Rust apps through

> **[CONSTITUTION.md](CONSTITUTION.md)** is binding. The guard cites it by
> section.

**Start every session with `docs/planning/handoff.md`**, then `roadmap.md`
and `plan.md`. `docs/planning` is a git repository of its own, which this
one ignores. It has no remote yet.

## What this is

Ignibyte is Rustal rebuilt on Laravel Rust (`laravel/rust-framework`, pinned
at tag `v0.2.0`). Laravel Rust is the framework. Ignibyte is the recipes, the
entity specs, the generated React frontend, the gate and the workflow
engine. The closed Rustal tree, `/Volumes/Ext/Projects/rustal-nextgen` at
`a31c0da`, is the parts bin. `handoff.md`, "Reuse map", says what may be
copied, what is adapted, and what is only read.

This repository builds the core. The project workflow, the engine an app's
agent works a ticket with, comes later (roadmap Phase 3). Lotline
(`/Volumes/Rustal/Projects/lotline-rustal`) is the first app it reaches. Until
then, Lotline stays on its rustal-nextgen pin.

## Where it runs

The Mac mini. Source `bin/env.sh`, from bash or zsh, before any cargo or
npm. It sets:
- `CARGO_HOME=/Volumes/Ext/Builds/cargo-home` and
  `RUSTUP_HOME=/Volumes/Ext/Builds/rustup`, which are shared with other
  projects (never delete them);
- `CARGO_TARGET_DIR=/Volumes/Ext/Builds/target/ignibyte-core`;
- `TMPDIR=/Volumes/Ext/tmp`;
- a `PATH` that starts with `~/.local/bin` (shellcheck, gitleaks) and
  `~/.cargo/bin` (cargo, typos). This Mac has no Homebrew, and node is not
  installed yet: the ticket that brings in the frontend installs it.

`CI` and `RUSTUP_TOOLCHAIN` are unset, so `rust-toolchain.toml` decides the
toolchain.

PostgreSQL 18 answers on port 5434, with its socket in `/tmp`. Ignibyte's
databases start with `ignibyte_`. The site port is `127.0.0.1:8093`.
- `8090` is another project's service: never stop it.
- `8091` and `8092` are nextgen's and Lotline's.

Check a port with `nc -z -G 1 127.0.0.1 <port>`.

## The pipeline (the only way code ships)

```
/work → /pipeline:plan → /pipeline:code → /pipeline:test → /pipeline:docs → /commit
```

| Command | Role |
|---|---|
| `/work` | pre-flight checks, then hands off to plan |
| `/pipeline:plan` | the ticket, and the spec and notes pair: scope, recipes, EARS, files, test plan |
| `/pipeline:code` | the change, through its recipes |
| `/pipeline:test` | the proofs the plan names, then `bin/gate.sh --diff` green |
| `/pipeline:docs` | docs brought up to date, ticket closed, pair archived |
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
  (gitleaks) and `typos`.
- **Once `Cargo.toml` exists:** `fmt`, `clippy` (`-D warnings`), `pins`
  (`cargo test`) and `deny`.
- **Once `package.json` exists:** `tsc`, `eslint`, and with `--diff` the
  browser suite.

`--diff` writes the receipt only when every lane passed. Run it in the
background (Bash's `run_in_background`) to a log, and read the verdict from
the log. Never run two cargo commands at once, and never kill one.

## Rules a session keeps

- Rust follows the `rust-style` skill, `.claude/skills/rust-style/SKILL.md`.
- Decisions go in `docs/planning/plan.md` with their date.
- Nothing from Lotline's licensed theme enters this repository.
- Start a server in the background with `exec`, record its PID, and stop it
  with `kill -TERM <pid>`. Never stop a process by a name pattern: the Mac
  mini runs other projects' services.
- Laravel Rust is a beta. Pin it by tag, and move the pin on purpose, in a
  ticket.
