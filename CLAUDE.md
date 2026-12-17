# Ignibyte Framework: the layer an agent builds Laravel Rust apps through

> **[CONSTITUTION.md](CONSTITUTION.md)** is binding. The guard cites it by
> section.

**Start every session with `docs/planning/handoff.md`**, then `roadmap.md`
and `plan.md`. `docs/planning` is a git repository of its own, which this
one ignores. It has no remote yet.

The repository is `Ignibyte/ignibyte_framework` (`git@github.com:Ignibyte/ignibyte_framework.git`).
Its working checkout is `/srv/stacks/ignibyte_framework` on the desktop server.

> **The branch `views`.** React and Inertia are taken out (TICKET-062), and the
> pages come back as Laravel's templates with Tessera, a ticket at a time
> (TICKET-063 to 070, `docs/planning/intake/INTAKE-pages-drawn-by-rust.md`). Until
> then `ignibyte` refuses `vibe` and `make:vibe`, and names the ticket that brings them back. What
> this file says of those, of the library, the browser suite and the lanes
> `likeness`, `app` and `browser` is how they are at the tag `react-final`.
>
> **What is back.** `ignibyte make:shell` writes how a page is drawn, in `src/page/`
> (TICKET-063). A handler answers with `page(Struct)`; the struct's `impl Page` names its
> template in `resources/views/`, and its fields, with `Shared`'s, are the names that template
> may read. The middleware `draw` draws it whole, or the regions Tessera asks for;
> `tessera` holds the protocol; `errors` draws an error's page, and answers a write whose
> session is gone with 419. Which regions are sent is decided in `core.rs`, which Kani proves.
> Tessera is `public/tessera/tessera.js`, as released. `ignibyte-gates views` names a template
> that does not compile or reads what nothing gives it, and `markup` names `|safe`, a value with
> no quotes around it, and one printed into what the browser runs. The suite is
> `tests/browser/functional/`.
>
> The library and the look are back too (TICKET-064). A component is one file,
> `resources/views/components/ui/<name>.html`: a comment that says what it is for and declares
> each prop (`@prop tone: neutral|info = neutral -- …`, and `@slot`, `@icons`), then one macro of
> the file's name. `crates/views` reads both, and the `views` detector refuses a call with a prop
> the component has not, without one it requires, or with a value of another type. The look is
> daisyUI's classes (MIT) in two themes of ours, `resources/css/ignibyte.css`; `look.toml` sets
> them, and `ignibyte look own` hands the files over. Vite builds the stylesheet alone
> (`npm run build`). An icon is drawn by `ui/icons.html`, generated with those the app names;
> `just icons <version>` makes the list again from `lucide-static`. The suite has its projects
> `audit` and `visual` back: a page kind is in `tests/browser/pages.ts`, and a component's sample
> is a `section id="sample-…"` of the trial's home page. A contrast the audit cannot measure is
> a fault, so no words stand on an image. An answer to Tessera carries no nonce (`csp.rs`).
>
> Pages are composed again (TICKET-065): `make:page`, `make:layout`, `make:component` and
> `make:block` are back, and a page's spec makes a template, `resources/views/pages/<name>.html`,
> with the spec's hash in its first line. `crates/recipes/src/compose.rs` is the composer. A spec
> has no `[given]`: a value a page reads, `{name}` in a text or `{ from = "name" }` in a prop, is a
> field of its handler's struct, which the `views` detector holds. A component of the app's is
> `resources/views/components/app/<name>.html`, and a layout `resources/views/layouts/<name>.html`,
> whose comment declares its regions (`@region main`, `@region aside?`). The generated
> `src/page/layouts.rs` lists them, for the census and the audit. A block is read in `draw`,
> once the handler has answered with a page; one that cannot be read is logged and left out.
> A page is named as its template is (`reports`), in the surface, in the product model
> (`page:reports`) and in `main`'s `data-view`, which the audit reads.
>
> Cruds and forms are back (TICKET-066). What a page says of a
> field is made in Rust: the generated `FIELDS` of `src/crud/<name>.rs` or `src/forms/<name>.rs`,
> read by the shell's `src/page/fields.rs` (`Form`, `Detail`) and `src/page/list.rs` (`List`). A
> new kind of field is a `Kind` there, with its case in `ui/field-input.html` and
> `ui/field-value.html`. The handler's structs hold `form`, `row` or `list`, and are the app's. A
> refused form draws what was posted, and no control has a `maxlength`: a long paste is kept and
> refused. A stale edit answers 409 with the form as the row is now. `public/ignibyte/elements.js`
> has the elements `local-time` and `local-input`, which turn a UTC moment into the browser's
> zone; with no script it is UTC and says so. The markup detector allows no attribute printed by
> a macro, so each control writes out its own.
>
> Lists, members and a module's crud are back (TICKET-067). A list is typed in by the element
> `live-form` (`elements.js`): it sends the form 300 ms after the last key, as one step of history,
> and puts back what is being typed when an answer is drawn over it. `main` alone is asked for; the
> nav comes with it and is drawn as it was. `src/page/drawn.rs` (`page`, `Drawn`) is written into a
> module as well, with `fields.rs` and `list.rs`, for a module cannot name the app's types: a handler's
> answer carries types of Laravel's alone, and the app's `draw` draws it. `nav = false` in an entity's
> spec leaves its crud out of the nav, for an entity that a page of the app's own lists. After an edit
> of `elements.js`, its hash and version in `assets.html` are to be written again.
>
> `ignibyte new` is back (TICKET-068). Laravel's starter is React, so the recipe
> (`recipes/app/recipe.toml`) says what of it an app has not: `remove` lists files and folders,
> `[[edit]]`s take out the crate's `inertia` feature and React's packages, and the shell writes the
> pages. Laravel's skill on Inertia goes, and the other three are taught the app's way.
> `ignibyte check` has the detector `views`; `types` and `lint` stay, over `tests/product/` and
> `vite.config.ts` alone. The starter as fetched is a fixture,
> `crates/recipes/tests/pins/fixtures/starter/`, which names React on purpose. The lane `app` is
> `bin/new-app.sh`.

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
agent works a ticket with, is `ignibyte wf` (Phase 4, below). Lotline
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

Kani 0.68.0 (`cargo kani`) is in `~/.cargo/bin` and `~/.kani`, with a
toolchain of its own, `nightly-2026-08-21`, which nothing else uses. Lean is
in `~/.elan`, at the version `lean/lean-toolchain` names.

shellcheck comes from apt, node 26 and npm are in `/usr/local/bin`, and
`just` and `psql` are in `/usr/bin`. The Mac branch of `env.sh` is kept for
the Mac mini copy.

The server is shared with other stacks under `/srv/stacks/` (aic,
aic-nextgen, lotline, elephc and others) and their ddev containers.
- Never stop, restart or change another stack's service or container.
- `127.0.0.1:8090` is taken, and so are the ddev ports.
- This project's ports: the trial app on **`127.0.0.1:8093`**
  (`just trial-serve`), the browser suite's copy of it on
  **`127.0.0.1:8094`**, and PostgreSQL on **`127.0.0.1:5493`**. Check a
  port with `ss -ltn | grep ':<port> '`.

No native PostgreSQL runs on the server: every other stack's database is a
ddev container. This project's own is the docker container
`ignibyte_framework-db` (`postgres:18`, volume
`ignibyte_framework-db-data`), managed only by `bin/db.sh` (`just db-up`,
`db-down`, `db-psql`). Its databases start with `ignibyte_`:
`ignibyte_trial` for `just trial-serve`, and `ignibyte_trial_gate`, which
the scenarios and browser lanes each empty and migrate on every run. Both belong to the
role `ignibyte_trial`, and `PUBLIC` may not connect to either. The
passwords are generated on this machine into `var/db/` (ignored by git,
mode 600); `trial/.env` holds the trial's URL and app key, also ignored.
`just trial-setup` makes all of it, and is safe to run again.

Visual baselines render on this server, and nowhere else.

## The pipeline (the only way code ships)

```
/work → /pipeline:plan → /pipeline:code → /pipeline:test → /pipeline:document → /commit
```

| Command | Role |
|---|---|
| `/work` | pre-flight checks, the Laravel Rust pin against upstream (`bin/upstream.sh`), then hands off to plan |
| `/pipeline:plan` | the ticket, and the spec and notes pair: scope, recipes, EARS, files, proofs, and the Verification Plan |
| `/pipeline:code` | the change, through its recipes, with its goldens, pins, scaffolding, planted cases, browser specs and the proofs of laws, run green |
| `/pipeline:test` | the agent verifies what it built by using it, records each check's command and output, then `bin/gate.sh --diff` green. No unit tests, no mutation testing |
| `/pipeline:document` | docs brought up to date, ticket closed, pair archived |
| `/commit` | one reviewed commit, a push to the upstream, then the planning repository's commit |
| `/seek` | an adversarial audit, which writes nothing |

## The guard (`.claude/hooks/guard.py`)

| Hook | Enforces |
|---|---|
| PreToolUse Write/Edit | A gated write needs one active spec at Plan PASS or later, with a filled `## Recipes` row (§3, §20). |
| PreToolUse Bash | A `git commit` needs a gate receipt that matches the tree. A `git push` needs HEAD's gated content to match the receipt, no active spec, and exactly `git push --porcelain [-u] <remote> HEAD:<branch>`, never forced (§0, §15). Lotline is pushed with `git -C /srv/stacks/lotline-ignibyte push --porcelain origin HEAD:main`, because `.claude/hooks/pushes.json` names it: its address, its branch, and a clean tree. |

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

On a commit or a push the guard allows no option of git's but `-C` and
`--no-pager`, and no `GIT_` variable. It judges every line of a command, its
comments and here-documents too. The guard reads a command's TEXT. Put commit messages in a scratchpad file
(`git commit -F <file>`), never inline.

## The gate

`bin/gate.sh --fast | --diff`. Each lane prints `=== <lane> ===` and a
`gate-result:` line, and the run ends with `gate-summary:`.

- **Always:** `shell` (shellcheck), `guard` (the guard's pin), `secrets`
  (`gitleaks dir` on the files git could commit, then `gitleaks git` on
  the history) and `typos`.
- **Once `Cargo.toml` exists:** `fmt`, `clippy` (`-D warnings`), `doc`
  (`cargo doc --document-private-items`, `-D warnings`), `pins`
  (`cargo test`), `deny`, `proofs` (with `--diff`: `bin/proofs.sh`, Kani on
  the laws and Lean on their models, then each proof's planted break refused;
  about three minutes), `drift` (`ignibyte regenerate --check` on the
  trial, red when a generated file differs from its spec or a seam is
  gone), `detectors` (`ignibyte-gates markup`, `scaffold`, `handbuilt`
  and `data` on the trial) and `surface` (the trial's binary built, then
  `ignibyte surface --check`: red when `trial/surface.jsonl` is behind
  the trial's routes, commands or pages; `just surface` rewrites it)
  and `trace` (`ignibyte trace` on the trial: red when a page, route,
  entity, job or command is told by no capability of `trial/product/`, or
  the model tells what the trial has not, or a scenario's spec proves
  nothing).
- **The browser guard** (`tests/browser/guard.ts`) also takes a region
  census: a page with a layout has each required region of it exactly once,
  and no other. The regions are in `trial/resources/js/layouts/regions.ts`,
  or in `<name>-layout.regions.ts` for a layout that names itself in
  `data-layout`. The
  suite makes its users with the trial's `user:create` (`account.ts`).
- **Once `trial/package.json` exists:** `tsc` (the trial's
  `types:check` and the suite's own `tsc`), `lint` (the trial's `vp check`:
  oxlint, the formatter, type-aware), and with `--diff` four more: `likeness`
  (the trial's `Overview` held to `trial/vibe/Overview.tsx`), `app`
  (`bin/new-app.sh`: an app made by `ignibyte new`, grown by recipes, its
  `ignibyte check` green, then a hand-written model and service refused; the starter is
  kept in `var/starter/`, the build in `target/new-app-target`; its scenarios run on
  `ignibyte_new_app`), `scenarios` (`bin/trial.sh scenarios`: the trial's
  product scenarios, then its audit, on `ignibyte_trial_gate`) and `browser`: the
  trial built (`bin/trial.sh build`), `ignibyte_trial_gate` emptied and
  migrated, then `tests/browser/`'s Playwright suite on 8094. The browser
  lane needs the database container up, and refuses any machine but this
  server (`bin/renderer.sh`).
- **The suite has three projects.** `functional`; `audit`, axe with WCAG
  2.1 A and AA on each page kind, no rule disabled; and `visual`, each
  page kind against its baseline, with no pixel budget. The page kinds
  are `tests/browser/pages.ts`, each naming the `component` it shows.
  The census (`functional/census.spec.ts`) fails for a page of the
  trial's surface that no kind names, and the audit fails a kind that
  opens another page than it names. A new page needs `just surface`,
  then a kind, then `just visual-update`.
- **A baseline is written only by `just visual-update`**, never by a gate
  run. Open every image it writes and say in the notes what it shows.
  Mask what changes from run to run (`masked` in `pages.ts`); prefer a
  fixed value to a mask.
- **An audit fault in the library is fixed in the shell's template**,
  then `ignibyte regenerate` and `just goldens`.

`--diff` revokes the old receipt before any lane. It writes a new one only
when every lane passed and the tree's fingerprint at the end equals the one
it started on (the `receipt` lane). An edit during the run means no receipt.
Run it in the background (Bash's `run_in_background`) to a log, and read
the verdict from the log.

One gate runs at a time: a second refuses before any lane, names the first
gate's pid and exits 2 (`flock` on `.git/ignibyte-gate.lock`). Wait for the
first; never kill it. Never run two cargo commands at once.

## The recipes (`crates/recipes`)

`ignibyte` is the crate's binary: `cargo run -q -p ignibyte-recipes --
<command>`, or `target/debug/ignibyte` once built. It works on the current
directory, or on `--root <dir>`.

- `ignibyte new <name> [--starter <dir>] [--no-install]` makes an app in
  `<name>/`: Laravel's starter fetched at the hash in
  `recipes/app/recipe.toml`, the recipe's `[[edit]]`s (each names the exact
  text it replaces, and refuses another starter), the shell, npm, cargo, the
  key, the surface and an empty git repository.
- `ignibyte check` is an app's gate: `generated`, `markup`, `scaffold`,
  `handbuilt`, `data`, `surface`, `trace`, `fmt`, `clippy`, `types`, `lint`, `likeness`, `scenarios` and `audit`, each run to
  its end with a `check-result:` line. It needs `ignibyte-gates` beside
  `ignibyte`: build both.
- `ignibyte make:module <Name>` makes a module: a Laravel package in
  `modules/<name>/`, registered through the app's generated
  `src/modules.rs`. `Cargo.toml` and `src/lib.rs` (outside its region) are
  seams. `make:entity … --module <name>` and then `make:crud` grow it; the
  React files stay in the app. A module knows a user as `Owner`, an id, and
  its `Provider` is given the app's `User`.
- `ignibyte make:entity <Name> --field <name>:<type>[:<arg>][:<rule>]…[:optional][=<default>]…`
  writes `entities/<name>.entity.toml` and, from it, the model in
  `src/models/`, the create migration, the row's TypeScript type in
  `resources/js/types/` and the snapshot in `entities/.schema/`.
- `ignibyte make:shell` writes the app shell: sign-in and sign-out, the
  shared `auth.user`, `user:create`, the layout with its regions and the
  library's first components, the home and error pages, and the page
  rules (`resources/js/lint/pages.ts`, wired into `vite.config.ts`).
  Every file is generated, or the look's are the app's (below). It refuses while
  `package.json` lacks a package the library imports.
- A page is composed (`crates/recipes/src/compose.rs`). Its spec is a seam: its
  `template` (`list`, `detail`, `form`, `plain`), its `layout`, its `title`, the
  layout's other props (`[frame]`), what a plain page's handler gives it
  (`[given]`), and the components of each region (`[[regions.main]]`, with `props`
  and `text` or `holds`). Its React file is generated from it, stamped with the
  spec's SHA-256. The app's own specs are `pages/<name>.page.toml`, a crud's
  `pages/<table>/<page>.page.toml` (a module's in the module), the shell's
  `pages/shell/`. A component's props are read from its own file
  (`crates/vibe/src/library.rs`), so there is no second list of them. A spec holds
  no code: a page that needs some gets a component, by `make:component`. The
  printer lays a page out as the app's formatter does; when `npm run check` would
  change a generated page, the fault is in the printer. A React page with no
  `@generated` line is refused and never written over, but for the starter's,
  which `make:shell` replaces.
- The look (`crates/recipes/src/look.rs`): `look.toml` says `base` or `own`
  (`--look` on `new` and `make:shell`). The shell's outputs with `look = true` in
  its `recipe.toml` are generated in the first, with `look.toml`'s colors (`[colors]`,
  `[dark]`), radius, font and `[logo]`, and seams in the second. `ignibyte look own` hands them over, and there
  is no way back by command. `theme` (`system`, `dark`, `light`) is the mode before a
  visitor picks, in either look: `theme.html` alone has it, and puts the mode in force on
  the document (`data-theme`), where the menu reads it. A new library component gets `look = true`. No command
  writes over a look file with no `@generated` line.
- `ignibyte make:role <name> --about <text>` writes a role, `roles/<name>.role.toml`
  (a seam). `src/roles/` is generated from them all: `Role`, the middleware `only`
  and `may`. The first one adds the column `users.role`; `user:create --role` sets it.
  A user with no role, or one the app no longer has, may do nothing a role is
  needed for. `role::Access` is who may do a thing, in an entity's spec and a
  page's: `"user"`, `"anyone"`, or a list of roles.
- An entity has an `owner`, or an `[access]` with `read`, `write` and `delete`
  (`make:entity --read --write --delete`): its rows are then no one's own, and its
  crud's routes are held to the roles by `only`, before a body is read. Who may
  write may read. A list, and a reference's names, are shown to no one who may not
  read the rows: the recipes refuse the spec. A module has no `[access]`.
- A field of an entity with an `[access]` may have `read`, the roles that see it
  (`--field "cost:decimal:10,2:optional:read(admin)"`); one without is seen by whoever
  reads the row, and nothing is generated for it. `role::core::sees` decides, and Kani
  proves it. The server sends no key of such a field to anyone else (a row's, a
  filter's, a total's), ignores their filter and order by it, and keeps what it was
  when they post it. The library draws the fields it was sent. A search and the first
  order never use one, and one that a writer may not see is `optional` and in no
  unique index. A `make:list` page that shows one is given the user: when a field gets
  its `read` later, the handler, a seam, passes `&user` to `index`. After code passes,
  `wf status` names the fields everyone sees.
- `ignibyte make:crud <Entity>` writes the entity's crud.
  The handlers (`src/http/handlers/<table>.rs`) and the specs of the four
  pages (`pages/<table>/`) are seams, written once. The inputs,
  props and queries (`src/crud/<name>.rs`) and the field list and props
  types (`resources/js/crud/<name>.ts`) are generated. It refuses an
  entity with no `owner` and no `[access]`, or with a `json` field, or with a reference whose
  target is no entity or has no required `string` field to name a row by.
- `ignibyte make:page <Name> [--path <path>] [--label <text>] [--access
  user|anyone|<role>,<role>]` writes a page of the app's own. Its spec
  (`pages/<name>.page.toml`) and its handler
  (`src/http/handlers/<name>.rs`) are seams. Its React page
  (`resources/js/pages/<Name>.tsx`) is composed. Its route and its nav link
  (`src/routes/pages.rs`) are generated from every spec in `pages/`. It
  refuses a path with a parameter, a path the shell, another page or an
  entity's table has, and a file that exists.
- `ignibyte make:vibe <Name> [--from <file>]` begins a draft of a page,
  `vibe/<Name>.tsx`, with any markup; `ignibyte vibe check [<Name>]` names what
  of it cannot be rebuilt; `ignibyte make:page <Name> --vibe` makes the page
  from it. The rules are `crates/vibe` (`rules.rs` for an element, `classes.rs`
  for a class), pure text to text: a new rule goes in `golden/Everything.tsx`,
  a new refusal in `planted/`, then `just goldens`. The page's spec gets `vibe`,
  the draft's hash, and the components: a block of the draft with code in it
  becomes a component of the app's, `<Page><Heading>`. Remove the page's React file,
  and those of the components to change, to have it made again; its path, its
  handler and each component whose file is there stay. A draft is `Area::Draft`: no run, no lint, no build.
- `ignibyte vibe likeness [<Name>]` holds each page whose spec has `vibe` to its
  draft. `crates/recipes/src/likeness/` is the harness, written into the app's
  `target/likeness/` on each run: it draws both sides and measures them
  (`measure.ts`), and judges nothing. The verdict and the tolerance are
  `crates/vibe/src/likeness.rs`, pinned by planted drawings. When an ordinary
  draft comes out unlike, the fault is in a rule or a library part: fix that,
  never the tolerance, and keep the draft in `crates/vibe/golden/`.
- `ignibyte make:list <Name> --entity <Entity> [--column <field>]…
  [--search <field>]… [--filter <field>]… [--sort <field>]…
  [--total count|sum:<field>]… [--order <field>[:desc]] [--per-page <n>]` writes a
  page that lists an entity's rows: the user's own, or all of them when the
  entity has no owner. `ignibyte make:form <Name> --field …` writes a page
  with a form of its own fields. Both take `make:page`'s options. Each is a
  `[list]` or `[form.fields]` table in the page's spec: edit it, then
  regenerate. `src/lists/`, `src/forms/`, `resources/js/lists/` and
  `resources/js/forms/` are generated; the handler (a form's is `submit`)
  is a seam. A list takes no module's entity.
- `ignibyte make:members <Name> --access <role>[,<role>]` writes the page that lists the
  app's users and adds one, with a name, an email, a password and a role. It is for named
  roles alone: who opens it gives any role. Its `[members]` is a `[list]` with no `entity`,
  over `name`, `email` and `role`; what a user is to it is `users()` in
  `crates/recipes/src/members.rs`. `src/members/` and `resources/js/members/` are
  generated, and the roles it offers are `resources/js/types/roles.ts`, `make:role`'s. A
  field of type `password` is the library's; no entity and no `make:form` has one.
- An entity's own `[list]`, in its spec with no `entity`, is its crud's list: the same
  table, and no column changes with it. Both are `crates/recipes/src/list.rs`
  (`List`, what a spec says; `Half`, what a template is given) and the four
  templates of `recipes/list/` that the crud's include: `half.rs.tmpl`,
  `index.rs.tmpl`, `half.ts.tmpl`, `props.ts.tmpl`. Change a list there, once. The
  browser's side is the shell's `list-form.tsx` and `list-view.tsx`; they ask for
  the six list props alone (`LIST`), so a seam's own prop is not asked for again
  as a visitor types. A page past the last is the last.
- `ignibyte make:component <Name> --about <text>` writes a component of the
  app's own in `resources/js/components/app/`, and `ignibyte make:layout
  <Name> --about <text> --region <name>[:optional]…` a layout in
  `resources/js/layouts/<name>-layout.tsx`. Both are seams; their specs are
  in `components/` and `layouts/`. A layout has a required `main`, and its
  list of regions, `<name>-layout.regions.ts`, is generated.
- `ignibyte make:block <Name> --about --region --on <pattern>… [--except …] [--access …]
  [--weight <n>]` writes a block: something shown on many pages. Its spec
  (`blocks/<name>.block.toml`), what the server reads (`src/blocks/<name>.rs`) and its
  component (`resources/js/components/blocks/`) are seams. A pattern is a route
  (`/vehicles/{id}`), every page under one (`/vehicles/*`) or `*`. It is put into the pages
  that match as they are composed, so a page made later has it, and no page's spec names
  it. The prop `blocks`, in `src/blocks/mod.rs`, is read as the page is drawn, for who may
  see the block; one that cannot be read is reported and left out. Where a block stands is
  `recipes/block/templates/core.rs`, one file for the recipe, the app and Kani
  (`crates/proofs/src/blocks.rs`). A region a block stands in alone needs `empty:hidden` in
  its layout. A draft's page is held to its draft without its blocks.
- A field's spec says what its values may be, in `--field` or in the file:
  `min` and `max` (a number, or `"this_year+1"`, the year in UTC as the post is
  read), `pattern` (the whole text; in the file alone), `lower`, and `check`, the
  name of one of the app's. They are the form's: a rule changes no column.
  `set_by = "app"` (`:app`) is shown and on no form. `counter` is a number the
  database gives once (`:counter(1000)`, or a string's `:counter(L-,5)` for
  `L-00001`); added to a table with rows, it numbers them in the order of the
  field `by`. It cannot be given to a field that is there. All of it is
  `crates/recipes/src/entity/rule.rs`.
- How a field is called and shown is its spec's too (`crates/recipes/src/entity/shown.rs`):
  `label`, an enum's `labels` (in the file alone), and a number's `currency` (`USD`) or `unit`
  (`mi`), which also groups it in thousands. A number with neither is shown as it is. None
  changes a column. `numberOf` and `calledOf` in `types/fields.ts` draw them.
- An entity's `[[guard]]`, written in its spec, keeps a row as it is: `on` (`"delete"`,
  `"edit"`), `field` (a required enum), `is` (its values that keep the row) and `says` (why).
  It is in the `WHERE` of the statement that writes, and the reason is read after, when
  nothing was written. The crud's middleware `there` answers an edit of a row that is gone
  with 404 before the form is read.
- `ignibyte make:check <Name> --about <text>` writes a check: one function of a
  text, `src/checks/<name>.rs` (a seam), named by an entity's field or a form's.
  It refuses every text until it is written. A module has none.
- `ignibyte make:service`, `make:command` (`--command <name>`), `make:job`,
  `make:notification` and `make:middleware` (`--on web|all`) each take
  `<Name> --about <text>` and write a part: its spec in
  `parts/<name>.<kind>.toml` and its file, a seam, in `src/services/`,
  `src/console/`, `src/jobs/`, `src/notifications/` or
  `src/http/middleware/`. Laravel finds the first four by attribute. A
  middleware's line is a wire in `src/app.rs`. A notification goes to a
  `User` by mail, with its view in `resources/views/mail/`. None is made in
  a module yet, and no recipe makes an event, a listener, a policy, a
  seeder or a workflow.
- `ignibyte make:product --promise --audience [--never]…`, `ignibyte
  make:capability <verb-noun> --about --use <kind>:<name>… [--actor
  anyone|user|system|<role>] [--rule <name>]… [--scenario <id>] --starts --step…
  --outcome` and `ignibyte make:rule <noun> --says --held-by
  scenario:<capability>/<id>` write the product model, in `product/`, each
  file a seam. A capability's other scenarios (`refusal`, `edge`) are
  written in its file.
- `ignibyte trace` holds that model to the committed surface, both ways. A
  route is told by the page it serves (`page` on its line of the surface,
  for a route a recipe wrote) or by name, `route:DELETE /tasks/{id}`. What
  no capability uses is an `[[untold]]` of `product/product.toml`, with a
  reason. A role no capability has as its `actor` is untold too; an `[[untold]]` may name it, `role:<name>`. An `actor` may be a role not made
  yet, for a run to plan; the trace is red until it is. So a new page,
  route, entity, job or command needs a capability,
  then `just surface`.
- Each `[[scenario]]` is a seam, `tests/product/<capability>/<id>.spec.ts`:
  its start, its steps and its outcome by the model's names, each
  `unwritten` until someone writes what it does. Add a scenario in the
  capability's file, `ignibyte regenerate`, then write the spec; rename a
  step in both. The rest of `tests/product/` is generated: `app.ts` has
  `createUser` (with a role), `signIn`, `signOut` and `run` (a command of the app's), and
  `guard.ts` `expectAnswer` for an error answer a step asks for. No line of
  a scenario is over 90 characters.
- `ignibyte scenarios` builds the app, empties and migrates the database
  `SCENARIO_DATABASE_URL` names (the environment's or `.env`'s; refused when
  it has the name of `DATABASE_URL`'s), and runs the specs on a free port.
  On the trial: `bash bin/trial.sh scenarios`.
- `ignibyte audit` opens each page of the committed surface, light and dark, with
  axe (WCAG 2.1 A and AA) and the region census, on the scenarios' database.
  `crates/recipes/src/audit/audit.ts` is the browser's side, written into the app's
  `target/audit/` on each run, and measures; `audit.rs` judges, pinned by the planted
  `crates/recipes/planted/audit/` (`just goldens` writes its `faults.txt`). There is
  no way to turn a rule off, and none is to be added. Who opens a page is read from
  its route's middleware. A row for `/{table}/{id}` is made by the crud's form, what
  it refers to first; a field's `example`, or an entity's (a command), is in the
  entity's spec and alters no column. On the trial: `bash bin/trial.sh audit`.
- `ignibyte make:spec <name> --intent --capability <name>… [--recipe
  <command>]… [--out <text>]…` writes the spec of one change,
  `specs/<name>.spec.toml` (a seam), and its record,
  `specs/<name>.spec.jsonl` (generated): a line each for the spec, its
  capabilities, their scenarios as requirements, and the rules, with the
  SHA-256 of the record in its first line. A `[[requirement]]` of the spec's
  own is held by a check of `ignibyte check`, `check:<name>`. A spec for a capability answers
  seven questions (`crates/recipes/src/questions.rs`: who sees it, who changes it, which
  fields are private, and so on), each `by` the `request` or `assumed` (`--answer`,
  `--assume`, or in its file). The plan is held until all are answered, and `ignibyte wf`
  shows what was assumed. A run sets `state =
  "done"` when it completes: the record then stays as it was, and the
  `generated` check is red when it or the spec's fields are edited.
- `ignibyte wf start <name>`, `pass [--because]`, `status`, `note`, `reopen
  plan|code --because`, `abandon --because` work one change as a run, named as
  its spec. `pass` runs the phase's own checks: plan, a current open spec and
  nothing built, but for what `regenerate` writes on the run's base, which a newer
  `ignibyte` leaves behind; code, every check but the scenarios and the audit; test,
  those two, on the tree code passed on; document, a change to `docs/` or `README.md`, or
  why none; complete, the spec done and code's checks again. Each step is a
  line of `runs/<name>.run.jsonl`, chained by hash.
- `ignibyte make:workflow` writes `.claude/settings.json` and
  `.codex/hooks.json`, and the skills `vibe-page` and `vibe-intake` in
  `.claude/skills/` and `.agents/skills/`, all generated; `ignibyte new` runs it, and the trial
  has none. Each hook calls `ignibyte wf guard`, which answers 0 or 2: only
  exit 2 refuses a call in either client. What a path is to a run, and the
  phase that may write it, is `rustal_wf::Area` (`crates/workflow/src/area.rs`).
  A **ruler** is a file that measures the app: a run changes one only when its
  spec names it (`make:spec --ruler <path>`), which the code phase checks too.
  `GAPS.md`, where an agent says what `ignibyte` lacks, may be written at any time, and is no
  document of a run's.
  Codex ignores the hooks of a project its user has not trusted.
- `ignibyte wf wall [<commit>] [--since <commit>]` holds commits to the
  records they carry, from git alone and never from the working tree. Its
  planted commits are `crates/recipes/tests/pins/wall.rs`; a new way past it
  gets one there. The guard asks the same question (`wall::made`) of a commit
  about to be made.
- The laws are `crates/workflow` (`rustal_wf`): no file, clock or process in
  it, ever. Kani proves them (`src/run/proofs.rs`, `src/area/proofs.rs`). A
  changed law changes its proof and its planted break,
  `planted/<proof>.patch`: edit the source, take the diff, put it back. A new
  proof needs a break of its own name. Lean says the whole of it, of a record
  of any length (`lean/Laws/Run.lean`, its theorems in `Run/Proofs.lean`). The
  pin `the_laws_are_their_lean_model` holds the Rust to `lean/table.txt`: a law
  changed in one is changed in the other, then `just table`. A claim is a
  `#print axioms` line of `lean/Laws.lean` with a break of the model in
  `lean/planted/`; no `sorry`, and no library but Lean's own. The shell is `crates/recipes/src/workflow/`. A
  new law gets its planted record in `crates/recipes/tests/pins/workflow.rs`.
- `ignibyte regenerate` writes an alter migration for each spec edited
  since its snapshot, and rewrites the generated files, the shell's
  included once the layout exists, each crud's once its
  `src/crud/<name>.rs` exists, and the pages' once `pages/` holds a
  spec. `--check` writes nothing and exits 1,
  naming what is behind.
- `ignibyte surface [--check] [--bin <path>]` writes the app's surface,
  `surface.jsonl`: one JSON line for each route (from the app's own
  `route:list --json`), each console command (from its `list`) and each
  page under `resources/js/pages/` with the recipe that wrote it, then each
  entity, part, component, layout, capability and rule with its file and what it is for. From
  it the command writes `docs/wiki.md`, the same for a reader; `--check`
  holds both. It runs the app's built binary, `target/debug/<package>` unless `--bin`
  names it, and needs no database.
- `ignibyte find <text> [--kind <kind>]` says what the app has of a thing,
  with its file, and which recipe makes one. It reads the committed surface
  and the recipes, and needs no build. Run it before building: exit 1 means
  neither the app nor a recipe has it.
- `--dry-run [--json]` on a `make:*` or `regenerate` prints the writes
  and makes none.

A recipe is a folder, `crates/recipes/recipes/<id>/`: `recipe.toml`,
`templates/` and its goldens. `recipes/catalog.toml` lists the folders and
documents the fields, and `build.rs` embeds them.

- Never edit a file headed `@generated`, in the trial or in a golden.
  Change the spec or the template, then run `ignibyte regenerate` in
  `trial/` and `just goldens`. The golden's diff is the review.
- `src/models/mod.rs` is the app's file. The recipe owns only the lines
  between `// @generated:begin ignibyte models` and `// @generated:end`.
- A **wire** is one line a recipe needs in a file the app owns (the call
  to the shell's routes in `src/routes/web.rs`, the `auth` prop in
  `handle_inertia_requests.rs`, the theme's import in `app.css`). The
  recipe puts it beside an anchor line; it may be moved, never removed:
  the check says `unwired`.
- The library (`trial/resources/js/components/ui/`) and the layout are
  generated: change a template in `crates/recipes/recipes/shell/templates/`,
  then regenerate. A TSX or CSS template must already be in the trial's
  formatting (`npm run check` in `trial/` says so).
- `ignibyte` enters `--root` before it works, so rustfmt reads the app's
  own `rustfmt.toml`. The pins' seed carries the starter's.
- A crud's page changes in three places, by what is changing: a field,
  its label or its rule in the entity's spec; how every list or form
  looks in the shell's templates (`list-view.tsx`, `form-view.tsx`,
  `field-input.tsx`, `field-display.tsx`); one page's own title,
  layout or components in its spec, `pages/<table>/<page>.page.toml`.
- A reference's choices are the target's rows the user owns, or all of them
  when the target has no owner; the server holds a post to the same rows.
  A row others refer to is kept on delete, and its page says why.
- An edit is put to `/<table>/{id}/edit`, the form's own address, so a stale
  answer (409) and any later error stay on the form.
- A list is sent each row's id and columns, and of a reference the name
  alone. A seam that needs another field of a row adds its own prop.
- `make:entity` writes an index for each reference into the spec, the
  owner's with `created_at`. A reference added later needs its `[[index]]`
  added with it. A unique index is answered at the form's field.
- Sign-in takes five attempts a minute for an email and an address.
- A `datetime` is posted and stored in UTC, and typed and shown in the
  browser's zone. The suite's browser is in `America/Chicago`, so a moment
  that skips its conversion fails.
- `FieldInput` and `FieldDisplay` switch over every field type and end in
  `unreachable(field.type)`: a new type in
  `resources/js/types/fields.ts` fails `tsc` until both have its case.
- A page comes from a recipe, never by hand. The scaffold detector names
  a file no recipe wrote under `entities/`, `roles/`, `pages/`, `components/`,
  `layouts/`, `parts/`, `product/`, `specs/`,
  `src/{checks,crud,lists,forms,members,services,jobs,notifications}/`, `tests/product/` or
  `resources/js/{pages,components,layouts,crud,lists,forms,members}/` as `unwritten`, and a
  seam holding an `@generated` line as `marked`. A layout
  short of a region its list requires is `regionless`. The lint holds a page to
  the page rules: imports only from `@inertiajs/react`,
  `@/components/`, `@/layouts/`, `@/crud/`, `@/lists/`, `@/forms/`,
  `@/members/` and `@/types/`, no HTML element, no `className` or `style`.
- Rust holds no markup: the markup detector names an HTML tag in a string
  literal under `src/`, a `.tsx` outside `resources/js/` and a `.html`
  outside `resources/views/`.
- A capability in `src/` comes from its recipe. The hand-built detector
  names a Laravel mark (`#[model]`, `#[command]`, `#[middleware]`,
  `#[job]`, `#[singleton]`, …, a `with_services` call, or a function a
  route names) as `elsewhere` in a file no
  recipe wrote for it, and as `extra` when a starter file holds more of it
  than Laravel's starter does. A recipe says what its files may hold in
  `marks` (`recipe.toml`). A region or a wire gives the file around it no
  leave. Handlers are read from `surface.jsonl`, so run `just surface`
  first. The starter's marks are in `crates/gates/src/handbuilt/starter.rs`
  and move with the pin.
- A module touches only its own tables. `make:entity` refuses a reference
  across a module's boundary (its `owner` alone may be the app's `User`),
  and the data detector names another module's `models` as `foreign`, and
  `db::query!`, `db::raw!`, `db::table` or a held connection in any `src/`
  as `raw`.
- A recipe's `marks` are what its files may hold; `beside` names those its
  command does not make, so a finding does not send an agent to it.
- The strict content security policy is the shell recipe's
  (`src/http/middleware/csp.rs`, generated, and a wire in `src/app.rs`).
- A detector's planted cases live with it: `crates/gates/planted/markup/`
  `planted/handbuilt/` and `planted/data/` (each violating line marked `caught: <rule>`),
  and the crud golden planted in `crates/gates/tests/pins/`.
- `src/crud/core.rs` is the pure core: who may see a row, which ids can be
  one, whether an edit may be written. It does no I/O and imports nothing, and
  Kani proves its template (`crates/proofs/src/crud.rs`). What reads a Laravel
  type (a row's version, a form's choices, why a write was refused) is in
  `src/crud/database.rs`. Keep a new decision in the first, with a proof and a
  planted break.
- A migration is written once. Never edit one that exists: change the spec.
- `regenerate` refuses a change that makes a column hold less (a shorter
  `max`, fewer digits, an enum value gone, `text` to `string`): a row may
  not fit. Write that migration by hand, as the app's.
- An entity may not have a name the templates use, a name or a table of
  Laravel's, or a file that exists. The names are read from the templates'
  own `use`, `import` and type lines.
- A recipe writes all its files or none: each beside its place first, then
  moved. A region whose last line is gone is refused, never guessed at.
- The trial's `Note` and `Sample` are the two commands in
  `crates/recipes/tests/pins/golden.rs`, and its `Task` the one in
  `tests/pins/crud.rs`, run in `trial/`; then `make:crud Note`,
  `make:crud Task`, `make:page Reports`, and from `tests/pins/module.rs`
  `make:module Library`, its `Book` and `Loan`, and a `make:crud` for each.
  Its `OpenTasks`, `Feedback`, `Callout` and `Focus` are the four commands
  in `tests/pins/list.rs`; `Feedback`'s spec then uses the other two.
  Its `CheckDigit` and `Parcel` hold each rule of a field: `Parcel` got its two
  counters by `regenerate`, so the trial has that migration too. A page kind writes
  the first number over the one it was given (`numbered` in `pages.ts`).
  Its roles `admin` and `editor`, the shared entity `Announcement` with its
  crud, `UrgentAnnouncements`, `Handover` and `Upkeep` (each for some roles) are
  as `tests/pins/role.rs` makes theirs. Everybody sees the same announcements, so
  a page kind finds its own by a tag in the body.
  Its `Staff` is `make:members`, for admins.
  Its `Digest`, `SendDigests`, `SendDigest`, `TaskDigest` and
  `ServerTiming` are from `tests/pins/part.rs`, with bodies that work
  together: `digests:send` queues a job a user, and `queue:work` mails it.
- The nav has three props: `nav`, the app's cruds' lists, `modules`, the
  modules', and `pages`, the app's own pages for a signed-in user. A link has
  the `icon` and the `group` of its spec; `sidebar-nav.tsx` draws those with no
  group first, then each group under its heading, a module's under the module's
  name. A page for anyone has no link. The account and the sign-out are in the
  header's user menu, not in the nav (`signOut` in `account.ts`).
- An icon is a name of lucide's (`crates/vibe/src/icons.txt`, written by `just
  icons` from the trial's `lucide-react`, for a moved pin). `icons.ts` is
  generated from what the app's specs and components name, so one no one names
  is not bundled. A prop typed `IconName` takes one, in a spec and in a draft.
- The theme is a class, `dark`, set by `resources/views/theme.html` before the
  body, so a page never flashes; a wire in `app.html` includes it. A library
  component needs its `dark:` classes or the look's colors: the audit draws
  every kind light and dark. A menu is not modal, for axe; a drawer is.
- A `Button` is as wide as what it says. `wide` fills what it stands in.
- A page's title is `title` in its spec, or its `label`, which is also the nav
  link's text.

## Rules a session keeps

- Rust follows the `rust-style` skill, `.claude/skills/rust-style/SKILL.md`
  (Google's guide, then BeautifulRust), and is reviewed by `rust-review`.
  `[workspace.lints]` holds what clippy can: a new lint level goes there, never
  in source, and `SOURCE.md` says why one is off.
- Decisions go in `docs/planning/plan.md` with their date.
- Nothing from Lotline's licensed theme enters this repository.
- Start a server in the background with `exec`, record its PID, and stop it
  with `kill -TERM <pid>`. Never stop a process by a name pattern: the server
  runs other stacks' services.
- Laravel Rust is a beta. Pin it by tag, and move the pin on purpose, in a
  ticket.
