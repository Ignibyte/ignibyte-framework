# Ignibyte Framework

The core of the Ignibyte framework. Ignibyte is the layer an agent builds
Laravel Rust apps through, and that holds the agent to the method.

[Laravel Rust](https://github.com/laravel/rust-framework) provides the
framework: HTTP, the models, the queue, auth, mail, Inertia and the rest.
Laravel's own agent skills teach an agent how to write a Laravel Rust app.
Ignibyte adds the part that enforces:

- **recipes**: one `ignibyte make:*` command for each capability. Each has
  a golden, the seams an agent may edit, and a detector that refuses a
  hand-built copy;
- **spec-driven entities**: one TOML spec for each table. It drives the
  model, the migrations and the TypeScript prop types;
- **a generated React frontend**: Inertia pages built from one component
  library (shadcn plus our patterns). Rust holds no markup;
- **the gate**: the detectors, `tsc`, ESLint and the browser suite. A
  commit needs a green gate on that tree;
- **the workflow engine**: plan, code, check and complete, with frozen
  specs, an independent inspection and recorded evidence.

Ignibyte continues Rustal (`Ignibyte/rustal-nextgen`, closed 2026-12-05),
which is the reference and the source of parts.

## Status

Bootstrapped on 2026-12-05. This repository has its own build workflow:
`/work`, then `/pipeline:plan`, `/pipeline:code`, `/pipeline:test` and
`/pipeline:document`, then `/commit`. In Test the agent verifies what it
built by using it, and records what it saw. The gate is `bin/gate.sh`, and
the guard is `.claude/hooks/guard.py`.

The trial is under way (`docs/planning/roadmap.md`). Start a session with
`docs/planning/handoff.md`.

## Layout

- `crates/recipes`: `ignibyte-recipes`, the recipe engine and the
  `ignibyte` command. Empty for now.
- `crates/gates`: `ignibyte-gates`, the detectors the gate runs. It may read
  the recipes crate; the recipes never read it. Empty for now.
- `Cargo.toml`: the workspace, its lints (`missing_docs`, `unwrap_used` and
  `expect_used` denied, `unsafe_code` forbidden) and its MIT license.
- `rustfmt.toml`, `clippy.toml`, `deny.toml`, `_typos.toml`: the policy the
  gate's lanes hold the tree to.
- `trial/`: the trial app, Laravel's starter (`laravel/rust`) with
  `laravel-rust` pinned at exactly 0.3.0 and a strict content security
  policy. The trial's recipes write into it. `just trial-setup`, then
  `just trial-serve` (127.0.0.1:8093).
- `tests/browser/`: the Playwright suite the gate's browser lane runs
  against the trial, under a guard that fails a page on a CSP violation, a
  console error, an uncaught error or a missing strict policy.
- `bin/`: the gate, the fingerprint, the environment, the upstream check,
  this project's PostgreSQL container (`db.sh`) and the trial (`trial.sh`).

Source `bin/env.sh` before any cargo command. The toolchain is
`rust-toolchain.toml`'s.

## Where it lives

- The repository: `Ignibyte/ignibyte_framework`.
- The working checkout: `/srv/stacks/ignibyte_framework` on the desktop server.
- The workflow engine, which comes in Phase 3: `rustal_wf`.

## License

MIT (`LICENSE`), decided on 2026-12-14 to fit Laravel's ecosystem.
Ignibyte's crates are used as Git dependencies first; nothing is published
to crates.io yet.
