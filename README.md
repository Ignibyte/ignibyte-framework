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

No code yet. The first tickets are the trial (`docs/planning/roadmap.md`).
Start a session with `docs/planning/handoff.md`.

## Where it lives

- The repository: `Ignibyte/ignibyte_framework`.
- The working checkout: `/srv/stacks/ignibyte_framework` on the desktop server.
- The workflow engine, which comes in Phase 3: `rustal_wf`.

## License

MIT (`LICENSE`), decided on 2026-12-14 to fit Laravel's ecosystem.
Ignibyte's crates are used as Git dependencies first; nothing is published
to crates.io yet.
