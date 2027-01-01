# Ignibyte Framework: the layer an agent builds Laravel Rust apps through

> **[CONSTITUTION.md](CONSTITUTION.md)** is binding. The guard cites it by
> section.

**Start every session with `docs/planning/handoff.md`**, then `roadmap.md`
and `plan.md`. `docs/planning` is a folder this repository ignores, with a
git history of its own and no remote. It is backed up to the NAS,
`/mnt/nas/backups/ignibyte-planning/` (a bundle of its history, and a copy).

The repository is `Ignibyte/ignibyte_framework` (`git@github.com:Ignibyte/ignibyte_framework.git`).
Its working checkout is `/srv/stacks/ignibyte_framework` on the desktop server.

## How a page is drawn

Rust draws every page whole, from a template (`src/page/`, which `make:shell`
writes). A handler answers with `page(Struct)`. The struct's `impl Page` names
its template in `resources/views/`, and its fields, with `Shared`'s, are the
names that template may read. The middleware `draw` draws it whole, or the
regions Tessera asks for: `tessera.rs` holds the protocol, `core.rs` decides
which regions are sent, and Kani proves it. `errors.rs` draws an error's page,
and answers a write whose session is gone with 419. HEAD is answered as GET is, without the body, for the guests' home too. The requests of one session run one at a time: `one_at_a_time`
(`src/http/middleware/one_session.rs`, first in the web group) takes the cache lock
`session:<id>` before the session is read and lets it go when it is written, in a task of its own that a
browser gone away does not cut short, as Laravel's
`Route::block` does, so a part asked for while a form is posted cannot write its older session
over the form's errors. One that waits 10 s is 423. Laravel Rust takes no outside pull request,
and its maintainer closed this change upstream (#676, #684).

In the browser there is Tessera, `public/tessera/tessera.js`, served as it was
released, and `public/ignibyte/elements.js`, three elements of ours: `local-time`
and `local-input` turn a UTC moment into the browser's zone, and `live-form` sends
a list's form 300 ms after the last key. Every page works with neither. After an
edit of `elements.js`, write its hash and version in `assets.html` again. An answer
to Tessera carries no nonce (`csp.rs`). npm builds the stylesheet and runs the
checks in a browser, and a running app needs no node.

A component is one file, `resources/views/components/ui/<name>.html`: a comment that
says what it is for and declares each prop (`@prop tone: neutral|info = neutral -- …`,
`@slot`, `@icons`; the types are `text`, `number`, `flag`, `icon`, `list`, `data` and words), then one macro of the file's name. Its classes are daisyUI's
(MIT), in two themes of ours. What was before, with React, is at the tag
`react-final`.

## What this is

Ignibyte is Rustal rebuilt on Laravel Rust (`laravel/rust-framework`, pinned
at tag `v0.7.0`). Laravel Rust is the framework. Ignibyte is the recipes, the
entity specs, the templates Rust draws pages with, the gate and the workflow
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
| `/pipeline:test` | the agent verifies what it built by using it, records each check's command and output, then the delivery's gate green (§0). No unit tests, no mutation testing |
| `/pipeline:document` | docs brought up to date, ticket closed, pair archived |
| `/commit` | one reviewed commit, a push to the upstream, then the planning repository's commit |
| `/seek` | an adversarial audit, which writes nothing |

### One ticket, or a feature of several

A delivery is one ticket, or adjacent tickets that make one usable outcome (§3): one pair, one
gate, one review and one commit. The rows of `docs/planning/parity/DELIVERIES.md` are the groups that
are approved. Each member keeps its ID, its requirements, its checks and its own verdict, and a green
gate passes none of them by itself.

- `docs/planning/pipeline/_templates/feature.md` has what each pair adds, one of a single ticket too:
  `tickets:`, `section:`, `finishes:` and `gate:`, `## Members`, `## Open comparisons`, `## Affected
  behavior`, and in the notes `## Tested content` and `## Results`, where rows are only added.
- `python3 -IB docs/planning/parity/check.py`, run from this folder, holds a feature to the board. With
  `--tested` it asks for every required result, before the status says Test PASS. `--schedule` tells the
  full gates that are due, and `--ticket <n>` the ticket's frozen and added keys. Its planted cases are
  `planted.py` beside it: no gate runs them, so run them by hand after a change of either.
- **What the gate reads of planning:** `--feature` asks `check.py --authority` for the delivery's scope,
  plan, cases and results, and the commit and the push ask it again for a feature's receipt. `--diff` and
  a full receipt ask it nothing. The folder is outside the gated fingerprint, so an edit there alone
  leaves the fingerprint as it was, but may still have a feature's receipt refused.
- A commit's message has a line `Delivers: TICKET-<n>, …`. Each closed ticket says `delivered: pending`
  until the push, and then that commit's whole hash.

### How much verification to run

Follow Constitution §§3 and 7. The operator or delegated manager confirms
the plan. The worker completes Code, Test, the isolation preflight, the
gate and Document without routine stops. One delivery review covers
the diff, recorded results, risks and matching receipt before `/commit`.
Keep the phase statuses and required checks. A reviewer can follow the
same evidence across several criteria. Repeat a check only to resolve a
specific gap, failure or change to its inputs. Preserve real attempts.
Resume interrupted work at the first trustworthy boundary.

Stop for an unsafe operation, missing authority, an unresolved blocker or
a material change of scope. Never waive required probes, isolation,
independent actors specified by the behavior, or a green gate of the
scope the delivery needs.

## The guard (`.claude/hooks/guard.py`)

| Hook | Enforces |
|---|---|
| PreToolUse Write/Edit | A gated write needs one active spec at Plan PASS or later, with a filled `## Recipes` row (§3, §20). A feature's spec, one with `tickets:`, lists each ticket once, begins with the pair's own, and has them in `## Members` in that order. |
| PreToolUse Bash | A `git commit` is `git commit -F <file>` alone, after no other git write in the command, and needs a gate receipt of the tree, of what is staged and of HEAD. A `git push` needs HEAD to be the one commit made from the receipt, on what the remote branch was last seen at, no active spec, and exactly `git push --porcelain [-u] <remote> HEAD:<branch>`, never forced (§0, §15). Lotline is pushed with `git -C /srv/stacks/lotline-ignibyte push --porcelain origin HEAD:main`, because `.claude/hooks/pushes.json` names it: its address, its branch, and a clean tree. This repository's own address and branch are there too, as `"."`. |

- **Gated paths:** everything outside `docs/`, `README.md` and `CLAUDE.md`.
- **The fingerprint:** `bin/fingerprint.sh`, shared by the gate and the
  guard.
- **The receipt:** `.git/ignibyte-gate-receipt`, which only a green
  `bin/gate.sh --diff` or `--feature` writes. `bin/delivery.py` owns its format, the lists of
  lanes and the judgment of both walls. A full one asks nothing of planning. A feature's is held to
  what `check.py --authority` says of the delivery then: its scope, plan, cases, and the result and
  tested content of each required check.
- **Codex** has `AGENTS.md` and no hook: it asks the guard by hand.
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

`bin/gate.sh --fast | --feature | --diff | --affected [<case>]…`. Each lane prints `=== <lane> ===`,
a `gate-time:` and a `gate-result:` line, and the run ends with `gate-summary:`. A green run that writes
a receipt prints `gate-seal:`, with its scope, fingerprint, HEAD and the receipt's SHA-256, and before it a `gate-tool:` line
for each program that a lane ran, with its version and its bytes' SHA-256, or `unrecorded` (`bin/tools.sh`).

- **`--diff`** is every lane below, 21, and enough for any delivery. The delivery after which nothing of a
  roadmap section is open needs it, and so does one that qualifies a release or is in no section.
- **`--feature`** is the first seventeen, to `likeness`, then `affected`: the cases of the plan's
  `## Affected behavior`, each on a database emptied for it. It asks the board first, and refuses, exit 2
  and with the old receipt left, where the full gate is needed, a required result is owed, or a changed
  spec, picture, page or starter is covered by no case.
- **A case** is `app`, `audit`, `scenarios [<capability>[/<scenario>]]` or `browser
  [functional|visual|audit[/<file>.spec.ts]]`. One that ran no test is red. `--affected` runs those named,
  or the plan's, for a look: `bin/gate.sh --affected 'browser functional/resent.spec.ts'`. Neither it nor
  `--fast` writes a receipt or takes one away.
- `bin/gate-selftest.sh`, in the `guard` lane, runs the real gate with programs that only answer. **They
  cannot show how a real program reads its arguments**: after a change of `affected`, run `--affected` live.

- **Always:** `shell` (shellcheck), `guard` (the guard's pin), `secrets`
  (`gitleaks dir` on the files git could commit, then `gitleaks git` on
  the history) and `typos`.
- **Once `Cargo.toml` exists:** `fmt`, `clippy` (`-D warnings`, the trial's code too), `doc`
  (`cargo doc --document-private-items`, `-D warnings`), `pins`
  (`cargo test`), `deny`, `proofs` (not with `--fast`: `bin/proofs.sh`, Kani on
  the laws and Lean on their models, then each proof's planted break refused;
  about three minutes), `drift` (`ignibyte regenerate --check` on the
  trial, red when a generated file differs from its spec or a seam is
  gone), `detectors` (`ignibyte-gates markup`, `scaffold`, `handbuilt`,
  `data` and `views` on the trial) and `surface` (the trial's binary built, then
  `ignibyte surface --check`: red when `trial/surface.jsonl` is behind
  the trial's routes, commands or pages; `just surface` rewrites it)
  and `trace` (`ignibyte trace` on the trial: red when a page, route,
  entity, job or command is told by no capability of `trial/product/`, or
  the model tells what the trial has not, or a scenario's spec proves
  nothing).
- **The browser guard** (`tests/browser/guard.ts`) also takes a region
  census: a page with a layout has each required region of it exactly once,
  and no other. The regions are those the layout's
  comment declares, which the generated `src/page/layouts.rs` lists. The
  suite makes its users with the trial's `user:create` (`account.ts`).
- **Once `trial/package.json` exists:** `tsc` (the trial's
  `types:check` and the suite's own `tsc`), `lint` (the trial's `vp check`:
  oxlint, the formatter, type-aware), `likeness`, not with `--fast`
  (the trial's `Overview` held to `trial/vibe/Overview.html`), and with `--diff` three more: `app`
  (`bin/new-app.sh`: an app made by `ignibyte new`, grown by recipes, its
  `ignibyte check` green, then a hand-written model and service refused, and a counter added to a
  table with rows, its numbers read back; the starter is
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
  are `tests/browser/pages.ts`, each naming the page it `shows`.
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

`--diff` and `--feature` revoke the old receipt before any lane. They write a new one only
when every lane they need ran and passed, HEAD did not move, and the tree's fingerprint at the end
equals the one it started on (the `receipt` lane). An edit during the run means no receipt.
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
  `handbuilt`, `data`, `views`, `surface`, `trace`, `wiki`, `fmt`, `clippy`, `types`, `lint`, `likeness`, `scenarios` and `audit`, each run to
  its end with a `check-result:` line. `types` and `lint` are over `tests/product/` and `vite.config.ts` alone. It needs `ignibyte-gates` beside
  `ignibyte`: build both.
- `ignibyte make:module <Name>` makes a module: a Laravel package in
  `modules/<name>/`, registered through the app's generated
  `src/modules.rs`. `Cargo.toml` and `src/lib.rs` (outside its region) are
  seams. `make:entity … --module <name>` and then `make:crud` grow it; the
  templates stay in the app, and `src/page/drawn.rs`, `fields.rs` and `list.rs` are written
  into the module, which cannot name the app's types. A module knows a user as `Owner`, an id, and
  its `Provider` is given the app's `User`.
- `ignibyte make:entity <Name> --field <name>:<type>[:<arg>][:<rule>]…[:optional][=<default>]…`
  writes `entities/<name>.entity.toml` and, from it, the model in
  `src/models/`, the create migration and the snapshot in `entities/.schema/`.
- `ignibyte make:shell` writes the app shell: how a page is drawn, sign-in and
  sign-out, `user:create` (an email that another adds first is told as one that was there), the layout with its regions, the library, and the home,
  account and error pages. Every file is generated, or the look's are the app's
  (below). It refuses while `package.json` lacks a package the stylesheet needs.
- A page is composed (`crates/recipes/src/compose.rs`). Its spec is a seam: its
  `template` (`list`, `detail`, `form`, `plain`), its `layout`, its `title`, the
  layout's other props (`[frame]`), and the components of each region
  (`[[regions.main]]`, with `props` and `text` or `holds`). Its template,
  `resources/views/pages/<name>.html`, is generated from it, with the spec's SHA-256
  in its first line. A value a page reads, `{name}` in a text or `{ from = "name" }` in
  a prop, is a field of its handler's struct, which the `views` detector holds. The
  app's own specs are `pages/<name>.page.toml`, a crud's
  `pages/<table>/<page>.page.toml` (a module's in the module), the shell's
  `pages/shell/`. A component's props are read from its own file, so there is no second
  list of them. A spec holds no code: a page that needs some gets a component, by
  `make:component`. A spec is written as the app's formatter lays it out; when
  `npm run check` would change one, the fault is in the printer. A page is named as its
  template is (`reports`), in the surface, in the product model (`page:reports`) and in
  `main`'s `data-view`, which the audit reads.
- A component that opens something uses `commandfor` or `popovertarget`, never a script, and
  an app's own component wins over the library's of the same name. A draft's daisyUI classes
  are read as the Tailwind they stand for (`DAISY`, `crates/vibe/src/classes.rs`), and the
  rules for what opens are `pieces.rs` beside it.
- The look (`crates/recipes/src/look.rs`): `look.toml` says `base` or `own`
  (`--look` on `new` and `make:shell`). The shell's outputs with `look = true` in
  its `recipe.toml` are generated in the first, with `look.toml`'s colors (`[colors]`,
  `[dark]`), radius, font and `[logo]`, and seams in the second. `ignibyte look own` hands them over, and there
  is no way back by command. `theme` (`system`, `dark`, `light`) is the mode before a
  visitor picks, in either look: `dark` or `light` is written on the
  document (`data-theme`) as it is drawn, so it holds with no script; `page/look.html` then puts the
  visitor's own pick there, where the menu reads it. A new library component gets `look = true`. No command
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
- An entity with an `[access]` may be `single` (`make:entity Setting --single --read user
  --write admin`): one row alone, such as the business's settings, which its create migration
  writes with each field's default, and a check keeps the only one. Each field is optional or
  has a default, and it has no `[list]`, `[public]` or file. Its crud is the row's page at
  `/<table>` and its form at `/<table>/edit`, and nothing else; `src/crud/<name>.rs` gives
  `current()`, the row, read once a request (`#[laravel::once]`) however often code asks.
  `regenerate` refuses `single` changed on a table that is there.
- A crud's write of a shared row that is held to roles asks again, in its own transaction, whether its writer has one (`roles::still`): a new row, an edit, a file and the
  single row's edit where `write` (or a file's own) names roles, a deletion where `delete` does. Where the entity has a field for some roles, a new row and an edit ask again which of those the writer
  sees, as they are then. An edit, a deletion and a file lock the row first, then the user; a new row has no row to lock yet, and locks the user alone. A right that was lost first is 403 and
  nothing is written; a write that came first stands, and the change of its writer waits for it
  (`tests/browser/functional/overlap.spec.ts`). **Limits:** a write open to every signed-in user of an entity with no such field, a deletion open to them all, and an owner's write of their own row are not
  asked again, so one that began before its writer was turned off is still written. **An action's form that is older than its row still writes over it** (ticket 144).
- A field of an entity with an `[access]` may have `read`, the roles that see it
  (`--field "cost:decimal:10,2:optional:read(admin)"`); one without is seen by whoever
  reads the row, and nothing is generated for it. `role::core::sees` decides, and Kani
  proves it. The server sends no key of such a field to anyone else (a row's, a
  filter's, a total's), ignores their filter and order by it, and keeps what it was
  when they post it. The library draws the fields it was sent. A handler reads a number of the row its page shows with
  `Detail::number("<field>")`, never back out of the shown text. A search and the first
  order never use one, and one that a writer may not see is `optional` and in no
  unique index. A `make:list` page that shows one is given the user: when a field gets
  its `read` later, the handler, a seam, passes `&user` to `index`. After code passes,
  `wf status` names the fields everyone sees.
- `ignibyte make:crud <Entity>` writes the entity's crud.
  The handlers (`src/http/handlers/<table>.rs`) and the specs of the four
  pages (`pages/<table>/`) are seams, written once. The inputs, the
  `FIELDS` as the pages show them and the queries (`src/crud/<name>.rs`) are generated.
  `nav = false` in the entity's spec leaves the crud out of the nav. `create = false` leaves out its form for a
  new row, for rows that come from elsewhere (an action for anyone): no create page, no `POST /<table>`, no
  "New" button; the audit makes its row by the entity's `example` and reads the id from the list. A crud already
  made keeps its seams' `create`, `store` and button until the app takes them out. It refuses an
  entity with no `owner` and no `[access]`, or with a `json` field, or with a reference whose
  target is no entity or has no required `string` field to name a row by.
- `ignibyte make:page <Name> [--path <path>] [--label <text>] [--access
  user|anyone|<role>,<role>] [--layout <Layout>]` writes a page of the app's own. Its spec
  (`pages/<name>.page.toml`) and its handler
  (`src/http/handlers/<name>.rs`) are seams. Its template
  (`resources/views/pages/<name>.html`) is composed, and its handler answers `page(Struct)`. Its route and its nav link
  (`src/routes/pages.rs`) are generated from every spec in `pages/`. It
  refuses a path the shell, another page or an entity's table has, and a file that exists.
- A page's path may name one row: `/cars/{vehicle:slug}` by a field, `/tasks/{task}/sheet`
  by its id (`crates/recipes/src/row.rs`). The field is a required `string` with a unique
  index of its own, or a counter. Its route names the parameter by what it holds
  (`/cars/{slug}`), and a page under the entity's own table is `/<table>/{<entity>}/<word>`.
  `src/rows/<page>.rs`, generated, finds the row and gives the handler a `Detail`: to anyone
  the fields of the entity's `[public]` alone; to a signed-in user what its spec `shows`
  (`--show <field>[=<label>]`), of the row and of a row it refers to (`customer.address`, a
  user's `name`), under the page's labels, read by the page itself, so the entity needs no crud
  and the page shows nothing else (a bill of sale, never the margin); and with no `shows`, as the
  crud's `show` does. `shows` refuses a field some of the page's readers may not see, a file, a
  bare reference, and a referred entity they may not read. With no crud, the audit makes a row
  by the entity's `example` command, and opens the one its list links to, or the one whose id
  the command prints last. A row there is not, or not the reader's, is 404 in the page's own
  layout. A row's page has no nav link. Its spec's `called` (`--called "{year} {make} {model}"`) says what
  the row is called, each field in braces one the page shows to each of its readers: `Detail.called`,
  which is the page's title unless its spec says a `title`.
- An entity with no `owner` may have a `[public]`: `fields`, what anyone may see, and
  `when` and `is`, the values of an `enum` that keep a row to them (`entity/public.rs`). No
  field for some roles, no reference and no `json` is public. A row's page for anyone
  stands in the layout `Public` (the default) or `Print`. A public `file` or `files` field
  is shown there, and each file is given back under the page, `<page>/<field>/<name>`, by a
  handler of `src/rows/<page>.rs`, while the row is one the `[public]` keeps; a feed gives
  none.
- The shell has two layouts more: `Public`, the app's name and the theme's menu, and
  `Print`, the page's title and what it holds. `Public`'s name leads to its prop `home`, `/` unless a
  page's `[frame] home` says another; an error under that page's address leads there too (`layouts::at`
  gives the home with the layout). One page for anyone whose path names no row may be the guests' home
  (`for_guests = true`, `make:page`'s or `make:list`'s `--for-guests`): `draw` sends a guest who opens `/`
  there, and a signed-in user still gets the home page. `draw` draws a page in `Public` as a guest's,
  so it carries nothing of a signed-in user's, not even who they are in `tessera-layout`.
  An error on a page in either, or at an address under one (a file it gives back), is
  drawn in that layout (`error-public`, `error-print`, and `layouts::at`). Printed, any page is black on white with no nav, header, aside,
  footer or control (`print.css`, generated in either look).
- `ignibyte make:vibe <Name> [--from <file>]` begins a draft of a page,
  `vibe/<Name>.html`, plain HTML with any markup and no script; `ignibyte vibe check
  [<Name>]` names what of it cannot be rebuilt; `ignibyte make:page <Name> --vibe` makes
  the page's spec from it. The rules are `crates/vibe` (`read.rs` the HTML, `rules.rs`
  an element, `classes.rs` a class), pure text to text: a new rule goes in
  `golden/Everything.html`, a new refusal in `planted/`, then
  `IGNIBYTE_GOLDEN=write cargo test -p ignibyte-vibe`. What the library has no component
  for is an element with `data-component="<Name>"`, under a comment that says what it is
  for, and becomes the app's as written; the words that differ between two of them are in
  an element with `data-prop="<name>"`. The page's spec gets `vibe`, the draft's hash.
  Change the draft and run the command again: the regions are written anew, and its
  path, its label, its handler and each component whose file is there stay. A draft is
  `Area::Draft`: no run, no lint, no build.
- `ignibyte vibe likeness [<Name>]` holds each page whose spec has `vibe` to its
  draft. `crates/recipes/src/likeness/` is the harness, written into the app's
  `target/likeness/` on each run: it draws the draft with the app's stylesheet and the
  page as the running app serves it, on the scenarios' database, measures both
  (`measure.ts`), and judges nothing. The verdict and the tolerance are
  `crates/vibe/src/likeness.rs`, pinned by planted drawings. When an ordinary
  draft comes out unlike, the fault is in a rule or a library part: fix that,
  never the tolerance, and keep the draft in `crates/vibe/golden/`.
- `ignibyte make:list <Name> --entity <Entity> [--column <field>]…
  [--search <field>]… [--filter <field>]… [--sort <field>]…
  [--total count|sum:<field>]… [--order <field>[:desc]] [--per-page <n>]` writes a
  page that lists an entity's rows: the user's own, or all of them when the
  entity has no owner. With `--access anyone`, it lists the rows the entity's `[public]`
  keeps, in the layout `Public`, and uses no field outside it: a column, a search (by default
  the public text alone), a filter, a sort, a total and an order (but for `created_at` and
  `updated_at`). Its rows open the app's row page for anyone of the entity, by its id, when
  there is one (`item` in its spec). `ignibyte make:form <Name> --field …` writes a page
  with a form of its own fields. Both take `make:page`'s options. Each is a
  `[list]` or `[form.fields]` table in the page's spec: edit it, then
  regenerate. `src/lists/` and `src/forms/` are generated; the handler (a form's is `submit`)
  is a seam. A list takes no module's entity.
- `ignibyte make:members <Name> --access <role>[,<role>] [--at <version>]` writes the page
  that lists the app's users and invites one, with a name, an email and a role. It is for
  named roles alone: who opens it gives any role. Its `[members]` is a `[list]` with no
  `entity`, over `name`, `email`, `role` and `deactivated_at`; what a user is to it is
  `users()` in `crates/recipes/src/members.rs`. `src/members/` is generated, and the roles it
  offers are `make:role`'s. A field of type `password` is the library's; no entity and no
  `make:form` has one.
- A person invited is given an unknown password and mailed a link,
  `/invited/{id}/{version}`, signed for a day (`src/members/invitation.rs`), where they
  choose their own. The middleware `signed` refuses a link changed or out of date (`has_valid_signature`). The version
  is their `updated_at`, and setting the password writes only while it is the same, so a
  link works once, and a later invitation ends an earlier one: each refusal, `signed`'s too, is 403, "This link
  was used or is out of date.". A member's page, `/<path>/{id}` (`member.page.toml`, a
  seam), turns them off (`PUT …/off`): `deactivated_at` is set and the password changed,
  which signs out each session they have. Turned on (`PUT …/on`), they are mailed a new
  link. Its form changes their role (`PUT …/role`), read again at their next request. The
  last active user who may open the page stays on, and keeps a role that may: the users of
  its roles are locked, and `may_turn_off` and `may_change_role` in `src/members/core.rs`
  decide, which Kani proves (`crates/proofs/src/members.rs`). Who asks is asked again once those users are locked, for an
  invitation too: one who may not any more is 403, and that is told before a 409. The role form posts a marker of the role it
  opened with, and is 409 when the member's role is another now. Off and on post none and ask what is so now: off of one who is off, or on of one who is on, is
  409. A page is not refused for being old: when the role, or off or on, is as it takes it to be, it is written, whatever else of the member changed. A 409 shows what is there, and writes and mails nothing. The first members page
  also writes the cruds and the actions' halves that offer the staff, for they then offer active members alone, and refuses an app in which one of
  them was edited by hand (`members::following`). **A member given another role before they open their invitation is left with
  a dead link**, until they are turned off and on (ticket 144). The first members page writes the column's migration
  (`--at`, or `regenerate`'s for an older app). The sign-in form shows what a redirect
  flashed as `status`.
- `ignibyte make:dashboard <Name> --panel "<name> <show> of <Entity> [by …] [during …] [as …]
  [only …] [last <n>] [good up|down] [label <words>]"…` writes a page of panels, each a `[[panels]]` of its
  spec and a `Panel` in a region (`props = { panel = { from = "panels.<name>" } }`). `show` is
  `count`, `sum:<field>`, `average:<field>`, or `days:<date>[..<date>]`, the average days to
  today or to the other date; its first date may be `<reference>.<date>`, a date of the row a reference names
  (`days:vehicle.arrived_on..sold_on of Sale`), read by ids with no join, and then it has an end of its own. A
  `days` panel takes `during range:<date>`, and no `by`. `by` is `month:<date>` (the last `last` months, 12 unless said,
  each month with no row a zero) or a field (an enum, a bool, a string or a reference: the
  largest groups first, and the rest as one where they add up). A number with `during
  month:<date>` is this month's, beside last month's. One with `during range:<date>` counts the
  rows whose date is in the days the reader chooses (a number, the groups of a field, or with `by
  month:<the same date>` each month of them, 24 at most): `ui/range-form.html`, put first in
  `main`, asks with `from` and `to`, this month until they choose or when what they sent is not
  a range. `Range` in `shown.rs` reads it; `core::span`, the months it covers, is proved by
  Kani. `during year:<date>` keeps a number, a chart by a field or a `days` to the rows whose date is in the
  last twelve months, this one among them (`shown::days(now, 12)`); not with `by month:`, whose `last` says its
  months, nor `good`. `src/dashboards/` is generated:
  `<page>.rs` holds the queries, which read the panels in one transaction, `REPEATABLE READ,
  READ ONLY`, so no two disagree; `shown.rs` what a panel says; `core.rs` the months and which
  panel is asked for alone, which Kani proves. A panel's refresh link asks Tessera for
  `main/<name>`: the handler, a seam, reads that panel alone, and `draw` answers with
  `page/panel.html`; with no script the link opens the page again. `ui/panel.html` draws a
  number, columns, a line or bars with no script and no style: SVG sized by attributes, one
  series, a sentence of what it shows, and the numbers in a table under `details`. A panel is
  refused that counts a module's rows, another's rows for `anyone`, rows its page's readers
  may not read, or a field some of them may not see. A number is shown rounded half away from zero to its places.
- An entity's own `[list]`, in its spec with no `entity`, is its crud's list: the same
  table, and no column changes with it. Both are `crates/recipes/src/list.rs`
  (`List`, what a spec says; `Half`, what a template is given) and the two
  templates of `recipes/list/` that the crud's include: `half.rs.tmpl` and
  `index.rs.tmpl`. Change a list there, once. It is drawn by `ui/list-view.html`, and the
  element `live-form` asks for `main` alone as a visitor types. A page past the last is the last.
- `ignibyte make:component <Name> --about <text>` writes a component of the
  app's own, `resources/views/components/app/<name>.html`, and `ignibyte make:layout
  <Name> --about <text> --region <name>[:optional]…` a layout,
  `resources/views/layouts/<name>.html`. Both are seams; their specs are
  in `components/` and `layouts/`. A layout has a required `main`, and its comment
  declares its regions (`@region main`, `@region aside?`).
- `ignibyte make:block <Name> --about --region --on <pattern>… [--except …] [--access …]
  [--weight <n>] [--load after|visible --height <n>] [--refresh <n>s] [--live <Entity>]…` writes a block: something shown on many pages. Its spec
  (`blocks/<name>.block.toml`), what the server reads (`src/blocks/<name>.rs`) and its
  component (`resources/views/components/blocks/`) are seams. A pattern is a route
  (`/vehicles/{id}`), the path of a page's spec (`/cars/{vehicle:slug}`), every page under one (`/vehicles/*`) or `*`;
  the spec keeps it as it was written, and what is generated has the route. It is put into the pages
  that match as they are composed, so a page made later has it, and no page's spec names
  it. `draw` reads it (`src/blocks/mod.rs`) once the handler has answered with a page, for who may
  see the block; one that cannot be read is reported and left out. Where a block stands is
  `recipes/block/templates/core.rs`, one file for the recipe, the app and Kani
  (`crates/proofs/src/blocks.rs`). A region a block stands in alone is `hidden` by
  its layout while it is empty. A draft's page is held to its draft without its blocks.
- A block with `load` (`after`, `visible`) or `refresh` (`30s`, 5 to 3600) in its spec is a
  **part**, which Tessera asks for by itself. `load` needs `height`, the pixels held for it,
  so that nothing moves. A part has no route: it is asked for at its page's own address, so
  the page's handler runs again each time and says who may see it. What is read, held or left
  is `due` and `is_parts` in `recipes/block/templates/parts.rs`, which Kani proves. `components/parts/` draws
  each in its place (held, shown, or not read, with a way to ask again) and `page/answer.html`
  the answer of parts alone; both are generated only in an app that has a part.
- A block with `live` (`--live Task`, the app's entities whose writes change it), or a
  dashboard's panel with `live` (its own entity: `--panel "open count of Task live"`), is a
  **live part**. The first one writes `src/live/` and two migrations: `live_versions`, a version
  for each entity, with the function `live_bump()`, and for each entity watched a statement
  trigger that bumps it. A page with one draws a hidden element with `data-stream` at its own
  address, and `draw` answers that stream (`Tessera-Request: stream`): each second it reads the
  versions, and for a part whose entity changed appends an element with `data-lazy`, so
  Tessera asks the page's handler for the part again; nothing of a row is in the stream. The
  event id is the versions (`3.0.7`), on the last event of a tick alone, so a stream that comes back sends what changed once, and one that dropped within a tick asks for each of its parts again. A browser that comes back online opens each stream again without its last event id
  (`elements.js`): a stream can stay open offline and send a tick whose part could not be fetched,
  so it asks again for each part changed since the page was drawn. Each
  tick reads the user again, and a part they may no longer see is dropped; with none left it
  sends `tessera-close`. A stream lasts a minute and then ends, so Tessera opens it again
  through the middleware: a user signed out is not answered with one. Which parts are asked for
  is `is_asked` in `recipes/block/templates/live_core.rs`, which Kani proves
  (`crates/proofs/src/live.rs`). With no script the part is drawn with its page.
- `ignibyte make:action <Name> --about [--on <Entity>] [--path] [--access] --write <Entity>…
  [--field …]…` writes an action: one write over several entities, such as a sale. Its spec
  (`actions/<name>.action.toml`) and its body (`src/actions/<name>.rs`, `run`) are seams; the
  form or the button, the routes, the locks and the transaction are generated
  (`src/actions/half/`). One `on` an entity is at `/<table>/{id}/<name>`, offered by the row's
  page; with no field it is a button alone. One on no row is at its `path`, with no nav link. A
  `reference` among its fields is a row the body is given, locked: for update when its entity
  is in `writes`, else as it is. `[when]` says which rows it is for (a required enum's values) and
  `[only.<field>]` which a reference may be set to: the page reads it to offer, and the lock to
  refuse. `invalid!(<field> => …)` in the body writes nothing. Each drawing of a form has a key,
  a row of `action_posts` written in the same transaction, so the same form sent twice is done
  once and both lead to the same page. What its post says when done is its `done` (`--done`),
  or "Done.". A field `reference:User` is a member of the staff, offered and locked as a crud's
  is (not for anyone). `[only.<field>]` with `field = "role"`, `is` (roles of the app) and `says` holds that member to roles: the form
  offers those alone, and the lock refuses another with `says`, by the role their row has as it is locked. `access` says who may
  run it, never who may be chosen. `[mine]` (`field`, a `reference:User` of
  the row; `any`, roles; `says`) holds it to the rows that name the user: its button is on no
  other row (`is_theirs`), and a post on one is refused with `says`. A capability tells it as
  `action:<Name>`, which tells its routes and its page. An action on a row whose spec says what
  it does to that row (`--sets status=closed --sets keeper=user`, `--clears <field>`, `--deletes`;
  `[sets]`, `clears`, `deletes` in its file) has its body generated, no seam
  (`crates/recipes/src/action/does.rs`): a value is an enum's value, `true`/`false`, a number, a text,
  `today`, `now`, `user` (a `reference:User`) or `{field}` of its form; it then goes to the row's page,
  or to the list when it deleted the row. A row another keeps (`on_delete = "restrict"`) is not
  deleted so, and `regenerate` refuses to write a body over one with no `@generated` line.
  One for anyone (`--access anyone`)
  on a row is a visitor's: its entity has a `[public]` and a page for anyone by its id
  (`/notices/{announcement}`), which offers it, and its form is under that page
  (`/notices/{id}/ask-about-notice`) in the layout `Public`, beside what anyone sees of the
  row. It locks only a row the `[public]` keeps (else 404), and its post is throttled to 10
  a minute an address. A module has none.
- A field's spec says what its values may be, in `--field` or in the file:
  `min` and `max` (a number, or `"this_year+1"`, the year in UTC as the post is
  read), `pattern` (the whole text; in the file alone), `lower`, `email` (a `string`'s: an
  address, typed in a control for one), and `check`, the name of one of the app's.
  `required_if = { field, is }` (`:required_if(status,blocked)`) makes an `optional` field
  needed while an enum the same form posts has one of those values, and the form says so. They are the form's: a rule changes no column.
  A `time` is a time of day, of no day and no zone: `HH:MM`, a whole minute from `00:00` to `23:59`,
  typed in the browser's own control, posted, shown and written in a spec so (`--field opens:time=09:00`).
  The server takes that text alone (`page::fields::TimeOfDay`; Laravel's own reading would take `0759`), so one
  that is not is refused once, before its check, and nothing is written. Its column is a `time` with a check
  constraint, `<table>_<column>_minute` (one past PostgreSQL's 63 bytes is shortened, with a hash of the whole, so that
  each column of a long table has its own), so no other program gives it seconds or `24:00`. PostgreSQL rounds to a
  microsecond before it asks, so `09:30:00.0000001` is kept as `09:30`. A value with seconds
  there all the same is shown whole and its form saves nothing until it is made a minute. It has no `min` or
  `max`: hours of business are a check's (`make:check … --of time`). `src/page/clock.rs`, pure, reads and says
  it, which Kani proves (`crates/proofs/src/clock.rs`). A list filters it by a range and orders by it, a seed gives
  `"09:30"` as text, an action `--sets opens=09:30`, and a feed says `09:30:00`, as JSON and as `xs:time`.
  An app with its own look takes the three lines that draw one, `time` beside `date`, into its `ui/field-input.html`,
  `ui/field.html` and `ui/list-filters.html`; until then its control is a line of text.
  `set_by = "app"` (`:app`) is shown and on no form. `counter` is a number the
  database gives once (`:counter(1000)`, or a string's `:counter(L-,5)` for
  `L-00001`); added to a table with rows, it numbers them in the order of the
  field `by`. It cannot be given to a field that is there. All of it is
  `crates/recipes/src/entity/rule.rs`.
- A field may keep files: `file`, one, or `files`, a set
  (`--field "photos:files:jpg,png,webp:largest(8mb):most(12)"`; `kinds`, `largest` and `most`
  in the file). The kinds are `jpg`, `png`, `gif`, `webp` and `pdf`, read from the bytes. The
  column is a `jsonb` list (`entity/file.rs`), and a row begins with none. No form posts one:
  its crud's row page adds and removes each, at `/<table>/{id}/<field>[/{name}]`, routed with
  the show (to read) and the edit (to write), and told by that page. Its `write` (`:write(admin)`,
  in an entity with an `[access]`) narrows who of the row's writers adds and removes one: its
  routes are held to `<FIELD>_WRITE`, and its page offers no control to anyone else. A file is stored under
  `<table>/<id>/<field>/` on the default disk before the row is locked, and deleted again
  only when the write is known to have failed: after a commit whose answer was lost it stays, for the row may name it, and a warning in the log
  names it. **So a file that no row's list names may stay in its row's folder.** It has no address. A process that is killed between the file and the list leaves one
  too, and logs nothing. Deleting the row normally removes its whole folder, such a file with it; no command looks for one before that. A file is given back with its kind, its name as its `ETag`,
  304 and ranges; the tag may be weak, one of a list or `*`, and a file the disk has lost is 404 whatever tag asks. A 304 states no length, by a body of no
  known size: with an empty text axum would say zero to HEAD alone. A file on a list goes with its row. A `[[guard]]` on `edit` keeps the row's files too: none is added or
  removed, and the page offers neither. `src/crud/files.rs` holds what every crud with files does.
  The shell's `src/config/filesystems.rs` adds the disk `scenarios`
  (`storage/app/scenarios`): the scenarios, the audit and the browser suite store files
  there, and empty it with their database. A row's own page and an action's show the files,
  and add or remove none.
  No module, `read`, index, rule, list, form or action has one.
- `ignibyte make:seed <Name> --about --entity <Entity> --by <field>… [--owner <email>]` writes a seed: the rows
  an app is tried with, as data. Its spec (`seeds/<name>.seed.toml`, a seam) has a `[[row]]` for each row, of its
  fields' values; `make:seed` writes one from the fields' examples. `src/seeds/` is generated: a Laravel
  `#[seeder]` for each, run by `db:seed <name>`, which finds each row by its `by` fields (`first_or_create`) and
  makes the ones that are not there, so a second run adds none. A required field a row leaves out takes its
  `example`, else its default; an optional one is none. A date is `YYYY-MM-DD`, `today`, or `today-<n>` and
  `today+<n>` days; a moment `YYYY-MM-DDTHH:MM:SSZ`; a time `"HH:MM"`; a decimal text; `json` any TOML value. A reference names a
  row of the target's own seed by its one `by` field, and that seeder runs first; a reference to `User`, and an
  entity's `owner` (the seed's `owner`), name a user by email, whom `user:create` made. A row's value is held to
  its field (`max`, `min`, an `enum`'s values, `lower`, `email`), and no file, `files` or counter is given. No
  value is worked out by code, and a module has none (`crates/recipes/src/seed.rs`, `tests/pins/seed.rs`).
- `ignibyte make:feed <Name> --about --entity <Entity> --field <field>… [--filter <field>]…
  [--order <field>[:desc]] [--when <enum>:<value>,…] [--json-path <path>] [--xml-path <path>]
  [--per-page <n>]` writes a feed: an entity's rows as JSON or XML for another system, to
  anyone. Its spec (`feeds/<name>.feed.toml`) is a seam; `src/feeds/` and the schema of its
  XML (`feeds/<name>.xsd`) are generated. Its entity has a `[public]` and no `owner`, and
  it gives the id and the fields it names of the rows that `[public]` (and its own `when`)
  keeps, never more: a field not public, a filter not among its fields, or a path the app
  has, is refused. Its routes are outside the web and api groups (`.routes(...)`, a wire in
  `src/app.rs`), so an answer has no session and no cookie, and they are throttled to 120
  a minute an address. JSON is `{data, total, page, per_page}`, and one row is
  `<json>/{id}`; XML is every row. Another parameter, or a value its field cannot be, is
  400, and a row there is not 404, each in its format. An answer's `ETag` is a hash of its
  bytes, and `If-None-Match` with it is 304. XML is written by `src/feeds/core.rs`, whose
  text is proved by Kani (`crates/proofs/src/feeds.rs`). A capability tells it as
  `feed:<Name>`, which tells its routes.
- `ignibyte make:export <Name> --about --from <dashboard> [--panel <name>]… [--label <text>]
  [--keep <days>]` writes an export: a dashboard's panels as a CSV, for a spreadsheet. Its spec
  (`exports/<name>.export.toml`) is a seam; `src/exports/` is generated, with the table `exports`
  (the first one's migration, `--at`). The dashboard's page gets `ui/export-forms.html` in
  `actions`, a button that posts the days the page shows to `/exports/<name>`, held to the
  page's roles; a job (`export_<name>`) reads the panels as the page does (`Asked::over`,
  `Panels::rows`), writes the CSV (`csv.rs`, pure: each cell quoted, and one that begins `=`,
  `+`, `-`, `@` begun with `'`), keeps it on the default disk and tells the user in the inbox,
  which it needs. The row is written first, in a transaction of its own; then a second one locks it, writes the file and keeps the notice. So a job that
  fails, is killed or meets a pruning leaves a row that a later pruning finds its file by, or neither, and the address is 404 until the file is whole. **That holds for the job and the
  pruning alone.** A user who is deleted takes their exports' rows by the table's cascade, which goes past the pruning, and the files stay with no row (ticket 151). A pruning locks each row as it deletes it, goes on past a file it cannot delete and then ends with an error. It deletes a folder
  only when that is `exports/<the row's user>/<a UUID>/` with nothing else in it, and else the one file. **A job run again after a lost answer makes a second export
  and a second notice** (ticket 144). `/exports/{id}` gives the file to who asked for it alone, until `keep` days
  (7 unless said, 1 to 365) are gone, else 404; `exports:prune [--at]`, and a daily task at
  03:15, delete what is out of date. A capability tells its button by the dashboard's page and
  its file as `route:GET /exports/{id}`. A module has none.
- `ignibyte make:calculator <Name> --about --input <name>:<kind>[=<default>]… --output "<name>:<kind>
  = <formula>"… [--says "<comparison> => <text>"]…` writes a calculator: a form of numbers whose
  outputs formulas work out. The kinds are `money` (`$20,355.57`, grouped by the server as the browser groups it, a `slice` at a time, and above
  the trillions one group), `number` and `percent`.
  A formula has numbers, the inputs and the outputs before it, `+ - * /`, `pow`, `min`, `max`,
  `round` (half away from zero) and `abs`, and `if <comparison> then <a> else <b>`; a comparison is
  `< <= > >= =`, joined by `and`, `or` and `not`. `crates/recipes/src/calculator/formula.rs` reads it
  into one tree and writes it twice, as an expression of Tessera's no-eval engine and as Rust, with
  the same parentheses. Its spec (`calculators/<name>.calculator.toml`, with each number's `label`) is
  a seam; `src/calculators/` and its component, `components/calculators/<name>.html`, are generated.
  The component is a GET to the page itself: in the browser each output is a `data-computed`
  signal, worked out as an input changes with no request, and with no script the handler draws the
  outputs from the query (`Query(given): Query<<name>::Given>`, then `given.shown(Defaults::default())`
  as a field of its page, `calculator` in its spec's props). A field that is empty or does not read
  is its default, in both. A `says` is drawn `hidden` by the server, and `data-attr:hidden` turns it
  in the browser. No word of the no-eval engine's own (`default`, `if`, `in`, …) may stand in an
  expression it is given: `docs/decisions.md` of Tessera lists them.
- How a field is called and shown is its spec's too (`crates/recipes/src/entity/shown.rs`):
  `label` (which may hold `:`, in a `--field` line's `label(…)` too), an enum's `labels` (in the file alone), and a number's `currency` (`USD`) or `unit`
  (`mi`), which also groups it in thousands. A number with neither is shown as it is. None
  changes a column. The shell's `src/page/fields.rs` says them.
- An entity's `[[guard]]`, written in its spec, keeps a row as it is: `on` (`"delete"`,
  `"edit"`), `field` (a required enum), `is` (its values that keep the row) and `says` (why).
  It is in the `WHERE` of the statement that writes, and the reason is read after, when
  nothing was written. The crud's middleware `there` answers an edit of a row that is gone
  with 404 before the form is read.
- `ignibyte make:check <Name> --about <text> [--of date|time]` writes a check: one function of a
  text, or with `--of date` of a `Date` and with `--of time` of a `Time` (`of` in its spec), `src/checks/<name>.rs`
  (a seam), named by an entity's field or a form's: a string's or a text's of a text, a date's of a date, a time's
  of a time, held when a form or a crud is made. A date or a time that does not read is its own rule's, never the check's.
  It refuses every value until it is written. A module has none.
- `ignibyte make:service`, `make:command` (`--command <name>`), `make:job`,
  `make:notification` and `make:middleware` (`--on web|all`) each take
  `<Name> --about <text>` and write a part: its spec in
  `parts/<name>.<kind>.toml` and its file, a seam, in `src/services/`,
  `src/console/`, `src/jobs/`, `src/notifications/` or
  `src/http/middleware/`. Laravel finds the first four by attribute. A
  middleware's line is a wire in `src/app.rs`. A notification goes to a
  `User` by mail, with its view in `resources/views/mail/`. None is made in
  a module yet, and no recipe makes an event, a listener, a policy
  or a workflow; a seeder is `make:seed`'s.
- A job may have a `schedule` (`make:job … --schedule "daily at 07:00"`), in UTC:
  `every <n> minutes` (n divides 60), `hourly at <mm>`, `daily at <hh:mm>` or `weekly on
  <day> at <hh:mm>` (`crates/recipes/src/schedule.rs`). The last two may end with a zone, by its
  IANA name (`daily at 18:00 America/Chicago`), and are then due at that time there, summer and
  winter: a time the clocks skip is due as much later as they went forward, one that comes twice
  the first time. `src/jobs/schedule/zoned.rs`, generated only in an app with such a job, finds its
  moments; `last` and `first` of `when.rs` choose among them, which Kani proves. Laravel's scheduler
  knows UTC alone, and `schedule:list` looks strictly after the present minute: so each such job has a
  task whose cron line, worked out as the process starts, is its one next minute after this one, and
  the task `jobs:due-in-zones`, every minute, queues those due in this one or in the one before, so a scheduler kept a minute late still asks, and the claim keeps it to once. That
  line names no year and is worked out by the host's clock: it is for the list alone. What queues asks `was_due`, by the app's clock. A job named as a file
  a schedule needs (`Runs`, `When`, `Schedule`) is refused in an app with a schedule. The seam of a job on a schedule has `pub moment:
  Timestamp`, the moment it runs for, which its body judges by. `src/jobs/schedule.rs`,
  generated, is the scheduler's task for each, and `jobs:run <job> [--for <moment>]`, which
  queues one by hand for the moment it was last due then. Either claims the job and the
  moment in `job_runs` (`src/jobs/runs.rs`) before it queues, and a unique index refuses a
  second claim, so a job is queued once for a moment. On the `database` queue, in the app's default
  database and the table `jobs`, the job is sent with `deduplication_id("ignibyte:job-run:<claim id>")`, and
  the trigger `job_runs_once` on `jobs` writes its id into the claim's `queued_id` in the same statement, or
  leaves it out when the claim has one; `queue` asks once more after an error, and a claim with no
  `queued_id` may be asked again. The trigger reads that mark alone, never a job's name or moment: the app's own
  dispatch and `queue:retry`, which clears the field, are queued. On another queue there is no mark, and the claim
  is `unmarked`, as are those from before the column (its default). The migration `add_queued_id_to_job_runs_table`
  comes with the first schedule, and by `regenerate` in an older app (`part::queued`). It says nothing of a job run
  twice. `tests/browser/functional/schedule.spec.ts` holds it. `src/jobs/when.rs` counts the
  moments, and Kani proves it (`crates/proofs/src/schedules.rs`) over every period a
  schedule may have. The surface lists a job's schedule; its next time is the app's
  `schedule:list`, as a committed file holds no clock.
- A notification's words may be its spec's (`make:notification … --field day:text --field
  titles:lines --subject "Tasks due"`): `[fields]`, what code gives it (`text`, `number`, `lines`,
  the first two optional with `?`), `[mail] says` and `[notice]` `title`, `says` and `link`, each line
  naming fields as `{field}` (`crates/recipes/src/words.rs`). Its Rust and its mail's view are then
  generated, and code only builds it (`DueReminder { day, titles }`); a line naming an optional field
  is left out when it has none, and a `lines` field alone on its line is a list. With no `[fields]` both
  are seams, as before; `regenerate` refuses to write words over one with no `@generated` line.
- A notification's `via` is `mail`, `app` or `mail,app` (`--via`). `app` keeps a notice,
  `Notice::new(title).saying(body).leading_to(path)`, in the inbox, which the first such notification
  writes: `src/inbox/mod.rs` (the channel `app`, the model `InboxItem`, the routes),
  `pages/inbox/index.page.toml` (a seam), its three migrations (the table, then the columns
  `body` and `key`, a second apart, the last two of which `regenerate` writes in an older app), and the nav's link. A queued delivery
  gets a key as it is put on the queue, unique in the table, so the same delivery run again keeps one notice. That is all it holds: one sent with no queue,
  or queued by an older program, has no key, and a job of the app's that runs again makes new deliveries, each with its own key, so a person may be told twice (142/V-7, ticket 144). `/inbox` lists
  a user's own, the newest first, with `ui/inbox-list.html`, each body's lines under its title; a post to `/inbox/{id}` reads
  one and goes where it leads, a path of the app, as a full visit (`Tessera-Full-Visit`), for it may be a file, and another user's is 404. Code queues a
  notification (`notification::to(&user).queue(…)`): each channel's delivery is then a job of
  Laravel's, tried three times (10 s, then a minute), then in `failed_jobs` with its error,
  and sent again by `queue:retry`. `--to address` mails someone with no account, a
  `Recipient { name, email }` of `src/notifications/mod.rs`, by mail alone.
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
  reason. `make:product` leaves what the shell wrote there; what the app already has and the
  model leaves out holds a run's plan. A role no capability has as its `actor` is untold too; an `[[untold]]` may name it, `role:<name>`. An `actor` may be a role not made
  yet, for a run to plan; the trace is red until it is. So a new page,
  route, entity, job or command needs a capability,
  then `just surface`.
- Each `[[scenario]]` is a seam, `tests/product/<capability>/<id>.spec.ts`:
  its start, its steps and its outcome by the model's names, each
  `unwritten` until someone writes what it does. Add a scenario in the
  capability's file, `ignibyte regenerate`, then write the spec; rename a
  step in both. The rest of `tests/product/` is generated: `app.ts` has
  `createUser` (with a role), `signIn`, `signOut` and `run` (a command of the app's), and
  `guard.ts` `expectAnswer` for an error answer a step asks for, and `offline(context, during)` for a browser a step takes offline, whose failed loads are then no fault. Chromium's `net::ERR_NETWORK_CHANGED` is the host's, not a page's (another stack's containers join and leave `docker0`): the scenarios' guard and the suite's count no fault for it and annotate the test `network-changed`, and they, the audit and the likeness open a page once more when it breaks a `page.goto` (Ubuntu's AppArmor refuses the browser a network namespace of its own). `pages.ts` is generated from the
  app (`crates/recipes/src/helpers.rs`): `field`, `fieldError`, `shown`, `fill` (a choice by its value or
  label, a flag by `true` or `false`, else typed, each by the name its field posts, as `book_id`) and
  `listed`; each crud's `create<Model>` (which answers the row's address), `edit<Model>` and
  `delete<Model>`, their buttons' words read from its page specs; each action a signed-in user runs on a
  row, by its name (`sendParcel(page, address)`, or with the values of its form), which waits for its
  `done`; and `open<Page>` for each page of the app's own with no parameter. A step that clicks a link
  waits for its address before it hands `page.url()` to one. `shared.ts` is the app's
  (a seam): what more than one scenario does is a function there, and an outcome may `expect` in one
  (`crates/recipes/src/proof.rs`). No line of
  a scenario is over 90 characters.
- `ignibyte scenarios` builds the app, empties and migrates the database
  `SCENARIO_DATABASE_URL` names (the environment's or `.env`'s; refused when
  it has the name of `DATABASE_URL`'s), and runs the specs on a free port. `ignibyte scenarios <capability>[/<scenario>]… [--repeat <n>]`
  runs those alone, each 1 to 100 times; a name the model has not is refused before anything is built. `check`
  and `wf pass` run them all, once. A scenario that needs more than 30 s says so in its spec (`test.setTimeout`).
  On the trial: `bash bin/trial.sh scenarios`.
- A scenario may move the app's clock: `clock = true` on its `[[scenario]]`, then `regenerate`, which writes
  `tests/product/clock.ts` (`travel(<seconds>)`, whole and from 1, ten years in all from the present, and `travelBack()`) while one says so.
  `ignibyte scenarios` runs those after the others, each and each repeat of it in a round of its own: the database emptied, and a
  server whose clock a Unix socket sets, `SCENARIO_CLOCK`, which no other run inherits. The server is a program beside the app
  (`crates/recipes/src/scenarios/clock/program.rs`), written into `target/clock/` and built there on the app's own lock, so the app has
  no route, command or setting for it. A run that fails stops none after it, and the command names each; what its browser
  left is in `target/clock/results/<capability>/<scenario>/<n>`. Such a run (`scenarios`, `check`, `wf pass`) is held by `clock/hold.cjs`: `ignibyte` becomes node with
  the same process id and starts itself again in a group of its own, so that a signal to that one process, or Ctrl+C, stops the round's server before the command ends. Once moved, the clock
  stands still, and it is the server's alone: a command a step runs, the browser and the database keep the host's time, and a session ends as it
  would by then. An app with a `[patch]` or `[replace]` is refused one. Clippy reads no text, so after an edit of the program lint
  `trial/target/clock/Cargo.toml` by hand (`--target-dir target`). The trial's is `add-member/link-out-of-date`; the golden is `recipes/product/clock`.
- `ignibyte audit` opens each page of the committed surface as each identity of the app: a
  guest, a user with no role, and one of each role. What each is due is worked out from the
  route's middleware and `roles` (`audit/due.rs`): the page, light and dark, with
  axe (WCAG 2.1 A and AA) and the region census; a 403 with the error page of the address's
  layout; or one redirect, a guest's to the handler marked `page(login)`, a signed-in user's from
  a page for guests to the one marked `page(home)`, a guest's from `/` to the page with
  `for_guests`. Each identity has a round, on the scenarios' database emptied anew
  (`Ready::renewed`, which refuses the app's own database each time), so an owned row is its own;
  a refusal is opened in the round of one the page is for, and counts only when it opened for
  them at that address, on that row. Whose a page is comes from its `tessera-layout`.
  `crates/recipes/src/audit/audit.ts` is the browser's side, written into the app's
  `target/audit/` on each run, and measures (`seen-<n>.json`, one a round); `audit/verdict.rs`
  judges, pinned by the planted `crates/recipes/planted/audit/` (`just goldens` writes its
  `faults.txt`, and the `due.txt` of its two apps). There is
  no way to turn a rule off, or to leave a role out, and none is to be added. A row for `/{table}/{id}` is made by the crud's form, what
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
  fields are private, and so on), or the first two alone when nothing it uses has rows, each `by` the `request` or `assumed` (`--answer`,
  `--assume`, or in its file). The plan is held until all are answered, and `ignibyte wf`
  shows what was assumed. Its `[[decision]]`s say what the plan makes of each source it read (`wf read`, below). A run sets `state =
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
- `ignibyte wf read --for '<what is asked>' [<address>]…` prints what the app already says of a change, before its plan is
  drafted (`crates/recipes/src/knowledge/`). It needs an open run (`wf start <name>` first), and stands alone in its call: no pipe, redirection or
  second command. With `--for` (1,000 bytes at most) and no address it prints the names there are. An address is
  `entity:Locker`, `entity:Locker/deposit`, `capability:<name>[/<scenario>]`, `rule:<name>`, `recipe:make:action`, `docs/<page>.md "<heading>"`, or
  another kind with a spec. A page is 8,000 bytes at most, all that is printed counted. A thing that is not there is a passage
  too, `absent`; when a spec file does not parse, it is "not known", exit 1, and nothing is recorded.
  **Printed is not returned.** A page counts once the client's hooks saw it come back whole and the same agent then named what stands
  with it, in a later and separate call (`wf read --took <name>`), before its first draft. In Claude Code the command prints that token, and `PostToolBatch` must give the page
  back byte for byte. In Codex `wf after` hands the page over itself, with a challenge in its middle, for a script may drop what a call
  printed; its limit is written in `.codex/hooks.json`. Until what was asked for is back, an early draft
  is **refused up front** when it is the first `Write`, `Edit` or `apply_patch` of a file in `product/` or `specs/` (the guard) or a `make:spec`, `make:capability` or `make:rule` (the command
  itself): nothing is written. A file there that already differs from the run's base may be edited further, for a repair; plan still judges it, and a late draft is mended
  only by reading again, then a higher `revision` and each early scenario written again. One written by a shell command **gets through**: it is noticed after the call, and plan holds it as `late`.
  A spec's `[[decision]]` has `id`, `revision`, `says`, `because` (`keeps`, `changes`, `absent`, `aside`, `asked`, `assumed`), `from` (addresses), `states` (the
  typed values it keeps) and `holds` (a scenario). A kept `min` or `max` needs both `cases` in that scenario, in its capability's file: the bound, accepted,
  and one step past it, refused; at code, a step of the scenario's spec has each value.
  What must be read and decided is worked out from the spec, its recipes and the diff (`scope.rs`). `wf pass` names each fault
  (`unread`, `unreturned`, `undecided`, `late`, `stale`, `contradicts`, `unapplied`, `misapplied`, `unheld`, `outside`, `unexercised`) and the command that mends it in the same run:
  read again, correct the decision, raise its `revision`. A regeneration alone asks for no source. What stands `for review` (prose, a role, an
  `aside`, a value never posted) is a reader's: no machine here judges it. The record keeps addresses and digests, never a source's text; the wall, and the guard at a commit,
  read each cited passage of the app out of git again, at the run's base or in the commit (`replay.rs`). Not a recipe's: it is the installed `ignibyte`'s own, and no
  commit holds it. Nor can git show that a page came back: the hooks' report is attested by the record, whose order alone is checked. That a decision followed its return is `rustal_wf::informed`, which Kani proves.
  The hooks run as the agent's own user, so this is a discipline and no wall. An older `ignibyte` cannot read a record with these events: move both programs together.
- A page of `docs/` the app's agent writes is held to the files it explains (`crates/recipes/src/explain/`). Right under a
  section's heading, `<!-- explains`, a file on each line and `-->`; `ignibyte wiki record <page>…` writes `git:<hash>`
  beside each, and `ignibyte wiki check` says what is owed. When a file's bytes change, each section that names it is owed
  **new words**: each statement of it (a sentence, an item, a cell) is of the moment it was first seen, and the section is of
  its newest one's (`rustal_wf::beside`, which Kani proves). So a hash, a layout, a heading, a comment or old words pay
  nothing. The moments are lines of the run's record (`Event::Explained`), kept whenever a hook or a command sees one, as digests of the statements and of each five words on end (`explain/seen.rs`): a draft may never ship, so no word of one is in a record, nor in a held pass's reasons (what `ignibyte` keeps for itself is in the app's `target/ignibyte/`, `git::scratch`, and not in `.git`, which Codex's sandbox closes; the one exception is `git::staged`'s copy of the index, `ignibyte-staged-<pid>`, which the guard makes in `.git` to judge a commit and deletes at once); what
  none saw is not told. A file that changed and no section names is `bare`, unless the recipes' plan has it byte for byte, or
  its regions and wires alone changed (`cover.rs`): a label proves nothing. A section of the base whose file changed may not
  go (`lost`) but by `was <page> "<heading>"` in the one that took its place. `wf pass` holds it from code on, and
  `--because` waives none of it; the wall and the guard ask `hold.rs` the same of git's trees. An app is held once a page
  has a marker or a completed run kept `check:wiki`, and cannot go back. `docs/wiki.md` is no such page.
- `ignibyte wiki revise [--check]` writes the wiki's revision, `docs/wiki/revision.jsonl`, and `rules.md` beside it (`crates/recipes/src/wiki/`):
  each rule with the lines that say it, and each scenario with the round of tests that passed on this very tree. `wf pass` of test keeps that round
  in `runs/<run>.seen.jsonl`. The revision holds no time, so one commit gives the same bytes. Never change what its format writes: the wall
  makes it again of old commits, so another way of telling it is another format beside it. An app that has a revision keeps it: Code tells
  one that is behind, and Document, Complete, `ignibyte check` and the wall refuse it.
- `ignibyte make:guide <Name> --about <text> --for user|operator --capability <name>…` writes a guide: its spec, `guides/<name>.guide.toml`, and its
  page, `docs/guides/<name>.md`, both seams. `wiki revise` writes the regions of the page, between `begin ignibyte guide` and `end ignibyte guide`, from the
  revision; the rest is the author's. An edited region is refused and never written over. **A hold keeps no word of a draft**: a
  record names an example's scenario only when the run's base had it (`guide::Stray`), and any other by its page and line; the command says it, and so does
  `wiki revise --check`. What cannot be read beside a hold is said, and the hold is recorded all the same.
- `ignibyte wf review ask` asks for a look at the change once Document has passed, and `accept` or `refuse <request> --by --because [--scripted]` decides it
  (`crates/recipes/src/workflow/review.rs`). A spec made with `--review` holds Complete until an acceptance stands. A decision is of one request, run,
  attempt, tree, promise and pages, and on anything else it is `stale`; a reopening ends each request before it, though the bytes come back
  (`rustal_wf::inspection`, which Kani proves). The lines are `runs/<run>.review.jsonl`. The guard refuses an agent's own `accept` or `refuse`. The program
  cannot tell who typed, so a decision is `attested` or `scripted`, and never shows that somebody looked.
- **Limits of a run**, seen and left: a section of `docs/` that a run writes of an entity it changes is `unread` at code unless its address was read, as absent,
  at plan (`wf reopen plan` is the way out); and a decision whose bound is corrected against the same source passes under its old `revision`,
  with no second `decided` line. Raise the `revision` always: nothing enforces it.
- `ignibyte wf after` is both clients' hook once a call is over, as a session begins, and at the events that show whether a page of `wf read` came back: a model's request, a child's start and end, a cut context (`workflow/after.rs`). It tells the
  agent what is newly owed, as `additionalContext` with exit 0, for a block or exit 2 takes the place of the tool's output in
  Codex. What is owed it reads from the app, never from the call; what came back, from the call's report (`knowledge/hear.rs`). The guard judges a `git commit` by the tree of what is staged
  (`git::staged`, on a copy of the index), so it refuses `-a`, a path, and any git call before it that may stage
  (`calls::unsure`): stage in a command of its own.
- `ignibyte make:workflow` writes `.claude/settings.json` and
  `.codex/hooks.json`, and the skills `vibe-page` and `vibe-intake` in
  `.claude/skills/` and `.agents/skills/`, all generated, and the region `agents` of the
  app's `AGENTS.md` (between two comments, `@generated:begin ignibyte agents`), whose text is
  `recipes/workflow/templates/agents.md`; `ignibyte new` runs it, and the trial
  has none. No hook has a matcher. In an app with a record they ask `ignibyte-pair hook` (below), else the `ignibyte` in `PATH`. The hook before a call is `ignibyte wf guard`, which answers 0 or 2: only
  exit 2 refuses a call in either client. What a path is to a run, and the
  phase that may write it, is `rustal_wf::Area` (`crates/workflow/src/area.rs`).
  A **ruler** is a file that measures the app: a run changes one only when its
  spec names it (`make:spec --ruler <path>`), which the code phase checks too.
  `GAPS.md`, where an agent says what `ignibyte` lacks, may be written at any time, and is no
  document of a run's; nor is any other Markdown file at the app's top but `AGENTS.md` and `CLAUDE.md`
  (`Area::of`).
  A run starts beside a changed `GAPS.md`, and beside what `regenerate` writes on the last commit.
  Both, `wf start` and plan, run `regenerate` again on that commit (`crates/recipes/src/workflow/replay.rs`) and compare each changed file.
  A new migration, which no replay dates alike, is held by its folder, its name after the version and its text, one file to one, at any
  real version later than the newest migration of the commit; out of the recipes' order, none of them is taken. Plan names one that is
  missing (`tests/pins/upgrade.rs`).
  Codex ignores the hooks of a project its user has not trusted.
- `ignibyte wf wall [<commit>] [--since <commit>]` holds commits to the
  records they carry, from git alone and never from the working tree. Its
  planted commits are `crates/recipes/tests/pins/wall.rs`; a new way past it
  gets one there. The guard asks the same question (`wall::made`) of a commit
  about to be made. A record keeps its tree's digest and not the rule it was taken by. So
  `rustal_wf::Counting` (`crates/workflow/src/counting.rs`) keeps today's rule, `Now`, and the one from before
  top-level Markdown was prose, `BeforeTopMarkdown`, and a run is held by one of them, whole. A change of what
  `Area` counts adds the rule it replaces there, frozen, with its column in the pin
  `a_rule_of_what_is_counted_does_not_move` (`tests/pins/older.rs`), or every earlier run is refused.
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
- `ignibyte regenerate` moves an older app, and its modules, to the Laravel Rust the
  recipes write for (`[starter] framework` of the `app` recipe, the one place that
  version is), and to the one `laravel-vite-rust` beside it (`vite`, there), whose line it adds to an app that has none.
  It edits those values alone, found in the parsed manifest (`crates/recipes/src/framework.rs`), and refuses, before it writes or deletes anything,
  a version that is newer or not three exact numbers, or a declaration that is patched, renamed, a path or of Git.
  Then it writes an alter migration for each spec edited
  since its snapshot, and rewrites the generated files, the shell's
  included once the layout exists, each crud's once its
  `src/crud/<name>.rs` exists, and the pages' once `pages/` holds a
  spec. `--check` writes nothing and exits 1,
  naming what is behind. It deletes, first, each file headed `@generated` in the folders only recipes write
  (`ignibyte_recipes::FOLDERS`, which the scaffold detector reads too) that no recipe plans now, as when its spec
  was deleted; a seam and a hand file are never deleted (`written::orphans`).
- `ignibyte remove:page <Name>` lets a page of the app's own go: its spec and its handler are deleted, the
  handler's lines written by hand counted, then `regenerate` (`src/remove.rs`). It refuses a crud's page or the
  shell's, a members page, and one a capability uses (tell the model first); what `regenerate` then refuses, such
  as a block placed on its path, puts both files back.
- `ignibyte surface [--check] [--bin <path>]` writes the app's surface,
  `surface.jsonl`: one JSON line for each route (from the app's own
  `route:list --json`), each console command (from its `list`) and each
  page under `resources/views/pages/` with the recipe that wrote it, then each
  entity, part, component, layout, capability and rule with its file and what it is for. From
  it the command writes `docs/wiki.md`, the same for a reader; `--check`
  holds both. It runs the app's built binary, `target/debug/<package>` unless `--bin`
  names it, and needs no database.
- `ignibyte handwritten` prints, as Markdown, each seam that is there held to what its recipe would write
  now (`entity::planned`, as `regenerate` plans): the code's, the scenarios' (`tests/product/`) and the specs'
  (`.toml`) apart, each filled one with the lines written into it beyond the recipe's, blank lines aside, and the
  totals (`src/handwritten.rs`). A file no recipe wrote is the scaffold detector's.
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
  to the shell's routes in `src/routes/web.rs`, the middleware in
  `src/app.rs`, the theme's import in `app.css`). The
  recipe puts it beside an anchor line; it may be moved, never removed:
  the check says `unwired`.
- The library (`trial/resources/views/components/ui/`) and the layout are
  generated: change a template in `crates/recipes/recipes/shell/templates/`,
  then regenerate. A new component has a sample in the trial's `gallery.html`. A CSS
  or TypeScript template must already be in the trial's formatting (`npm run check` in
  `trial/` says so).
- `ignibyte` enters `--root` before it works, so rustfmt reads the app's
  own `rustfmt.toml`. The pins' seed carries the starter's.
- A crud's page changes in three places, by what is changing: a field,
  its label or its rule in the entity's spec; how every list or form
  looks in the shell's templates (`list-view`, `form-view`,
  `field-input`, `field-value`); one page's own title,
  layout or components in its spec, `pages/<table>/<page>.page.toml`.
- A reference's choices are the target's rows the user owns, or all of them
  when the target has no owner; the server holds a post to the same rows.
  A reference to `User` (`--field "salesperson:reference:User"`) names a member of the
  staff: no entity, it is named by the user's `name`, and its choices are the users whose
  role is one of `Role::NAMES`. In an app with a members page, a new choice is an active member alone,
  in a crud's form and an action's, and the server holds a post to them; a row keeps a member turned off, whom its
  edit form offers beside them. A crud,
  a list's column and filter, a dashboard's group and an action's field take it (`crud::reference`); it is
  refused in an app with no role, and of an action for anyone. An action's may be held to roles, by its `[only.<field>]`. Who posted an action
  is `user` in its body, and needs no field.
  A row others refer to is kept on delete, and its page says why.
- A reference may search its choices (`choices = "search"`, `:search` in `--field`): a crud's form
  then reads no rows for it but the one the row names, and draws `ui/find-input.html`, a line with a
  datalist, each row offered as its name, `#` and its id (`Emma #12`). `elements.js`'s `find-choices`
  asks the crud's `GET /<table>/choices/<field>?q=` (to its writers; twenty, whose name holds `q`) 300 ms
  after the last key; with no script a whole name or `#<id>` is typed. The generated input takes the
  text (`#[fill(skip)]`), and `store` and `save` read it into the column (`<field>_named`): the id after
  a `#` (`core::named`, which Kani proves), else the one choice of that whole name; none or more than one
  is the field's error. The surface marks the route `choices`, which the audit does not open, and the
  audit types `#<id>` of the row it made. A list's filter, a dashboard, an action and a reference to
  `User` still offer every row. The trial's loan searches its book.
- A generated edit writes an `updated_at` later than the one it read, whatever the clock says (`core::after`, which Kani proves), so of two edits of one version one is 409 even when the
  clock stands still. An owned row's edit and deletion name the owner in the statement: a row given away meanwhile is 404 and stays as it is. An action's or an app's own write still takes the clock's time (ticket 144).
- An edit is put to `/<table>/{id}/edit`, the form's own address, so a stale
  answer (409) and any later error stay on the form. The form posts `seen`, a mark of
  each value it opened with (`src/page/marks.rs`, pure, which Kani proves), so the 409
  names the fields that changed since, and only those. No field may be named `version`
  or `seen`.
- An entity's `[[referred]]` (`from`, `by`, `columns`, `label`, `most`) lists, on its crud's page of a
  row, the rows of `from` whose reference `by` names it: the newest first, `most` of them (20 unless
  said, 1 to 100) and how many more, each opening its own crud page, or what it says with none
  (`No <label> yet.`). The rows are the reader's own when `from` has an owner, and none, with no list,
  for who is not in its `READ`. `from` has a crud, in the same module; a column is no file, json,
  reference or field for some roles (`entity/referred.rs`). `Detail.referred` holds them and
  `ui/detail-view.html` draws them under the card. The trial's book lists its loans; the golden's
  notice its incidents (`recipes/crud/referred`, `tests/pins/referred.rs`).
- A list is sent each row's id and columns, and of a reference the name
  alone. A seam that needs another field of a row adds its own prop.
- `make:entity` writes an index for each reference into the spec, the
  owner's with `created_at`. A reference added later needs its `[[index]]`
  added with it. A unique index is answered at the form's field.
- Sign-in takes five attempts a minute for an email and an address. By upstream's code (0.7.0, read and not run), an IPv6 address
  counts as its whole `/64`, here, in a visitor's form and in a feed.
- A `datetime` is posted and stored in UTC, and typed and shown in the
  browser's zone. The suite's browser is in `America/Chicago`, so a moment
  that skips its conversion fails.
- What a page says of a field is made in Rust, `src/page/fields.rs` (`Form`, `Detail`) and
  `src/page/list.rs` (`List`). A new kind of field is a `Kind` there, with its case in
  `ui/field-input.html` and `ui/field-value.html`. A refused form draws what was posted, and no
  control has a `maxlength`: a long paste is kept and refused.
- A page comes from a recipe, never by hand. The scaffold detector names
  a file no recipe wrote under `actions/`, `entities/`, `roles/`, `pages/`, `components/`,
  `layouts/`, `parts/`, `product/`, `specs/`,
  `calculators/`, `exports/`, `seeds/`, `src/{actions,calculators,checks,crud,dashboards,exports,lists,forms,members,rows,seeds,services,jobs,notifications}/`, `tests/product/` or
  `resources/views/{pages,components,layouts,page,errors,mail}/` as `unwritten`, and a
  seam holding an `@generated` line as `marked`. A layout
  whose declared region has no block, or that sends a region it does not mark, is
  `regionless`.
- Rust holds no markup: the markup detector names an HTML tag in a string
  literal under `src/` and a `.html` outside `resources/views/`; in a template, `|safe`, a
  value with no quotes around it, and one printed into what the browser runs. No macro may
  print an attribute.
- The `views` detector names a template that does not compile or reads what nothing gives
  it, as `nowhere` a form that posts (a call's `action`, a `<form method="post">`) or a cancel link that goes to
  a written address no route of `surface.jsonl` answers (a value in it stands for one segment; one wholly a value
  is not judged), and a call of a component with a prop it has not, without one it requires, or with a
  value of another type, and as `keyless` a `ui/form-view.html` (an own look's) that does not
  send a form's keys through `ui/form-keys.html`, which is generated in either look: `once`,
  `version` and `seen`; and as `unsaid` one that, with what it draws, never reads a field's `is_changed`, so that a stale
  form does not say what changed: an own look from before the library did. What it calls or includes is drawn (`drawn.rs`), what it only imports is not. `crates/views` reads the templates.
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
  `planted/handbuilt/`, `planted/views/` and `planted/data/` (each violating line marked `caught: <rule>`),
  and the crud golden planted in `crates/gates/tests/pins/`.
- A create form that is sent again makes no second row. Each drawing of one has a key, `_once` (no field's name), and `store` hands it with what was posted to
  `src/crud/sent.rs`, generated for the app and for each module. The key, the row and the row's id are written in one transaction, the key first, so forms sent at once wait for each other. The same form
  leads to the row it made; the same key with another text, or whose row is gone or no longer theirs, writes nothing and gives the form back with its text, why, and a new key, so the next press adds a row. The table is `crud_sends` (`<module>_crud_sends`, shortened with a
  hash past 46 bytes), its key is of the table, the user and the drawing, and it keeps a 64-bit mark of the values and none of the text. **A key is kept for a day**: sent after that, the form adds a row. No entity may
  have such a table's name. `core::again` decides it, which Kani proves; `tests/browser/functional/resent.spec.ts` sends them.
- `regenerate` writes that table's migration once in an older app. What makes a table is read from the migrations' tokens (`crates/recipes/src/schema.rs`): a create, a drop and a rename with the name written out. What it
  cannot tell, such as SQL or a block a condition may leave out, is refused as unclear. It does not see a name put together as the migration runs, a call after an early `return`, or a change made to a database by hand.
- An edit that is 409 shows, under "What you had typed", each value the form sent that differs from the row as it is now. Those need not be the fields that changed since it was opened, which the alert names: one that the user
  alone changed is there too. It is shown as text with its lines, in no control, never a secret, and kept nowhere (`Control.typed`, `ui/form-view.html`).
- Where the text a recipe would write whole begins with a recipe's `@generated` line, a file there that does not begin with one is not written over: `engine::apply` refuses it as `unowned` before any write, and `regenerate` before
  it deletes an orphan (`is_unowned`). **An output that has no such line is not held by this**, such as a JSON document, or Tessera's script and its license: a file there is written over. A file of one's own is
  moved elsewhere. A generated one that was damaged is copied, restored whole from the project's last commit, and then regenerated. Never add the line by hand (`tests/pins/unowned.rs`).
- `src/crud/core.rs` is the pure core: who may see a row, which ids can be
  one, whether an edit may be written. It does no I/O and imports nothing, and
  Kani proves its template (`crates/proofs/src/crud.rs`). What reads a Laravel
  type (a row's version, a form's choices, why a write was refused) is in
  `src/crud/database.rs`. Keep a new decision in the first, with a proof and a
  planted break.
- A row that generated code adds stands in `db::transaction`: outside one, Laravel Rust sends a statement again when the connection
  drops, and the row may be there twice. A seeder needs none, for `db:seed` runs in one. A new template that adds a row does the same.
- What is told to another store, such as Redis, is told by `db::after_commit`, never inside the transaction: a write made there at once stays when the transaction is rolled back (142/V-11).
  The `database` cache is in the transaction, and goes with it. What must arrive is a queued job, for a callback is lost when the process dies. No detector holds this yet: ticket 144 owes it.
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
  Its times are the settings' `desk_opens`, an inquiry's `call_at`, held to `OfficeHours` on the visitor's
  action, `Feedback`'s form and the crud, and a sample's `starts` (`tests/pins/time.rs`,
  `tests/browser/functional/times.spec.ts`).
  Its `CheckDigit` and `Parcel` hold each rule of a field: `Parcel` got its two
  counters by `regenerate`, so the trial has that migration too. A page kind writes
  the first number over the one it was given (`numbered` in `pages.ts`).
  Its roles `admin` and `editor`, the shared entity `Announcement` with its
  crud, `UrgentAnnouncements`, `Handover` and `Upkeep` (each for some roles) are
  as `tests/pins/role.rs` makes theirs. Everybody sees the same announcements, so
  a page kind finds its own by a tag in the body.
  Its `Staff` is `make:members`, for admins, whose scenarios invite a member, turn one off
  and on, and make one an admin.
  Its `Dashboard` is `make:dashboard`, over its tasks and parcels; the golden's is over
  `Incident`, for admins (`tests/pins/dashboard.rs`).
  Its `DashboardReport` exports that dashboard; the golden's `InsightReport` two panels of
  `Insight`, in `recipes/export/golden` (`tests/pins/export.rs`).
  Its block `YourTasks` and its dashboard's `open` panel are live over `Task`; the golden's
  are a block and a panel over `Incident`, in `recipes/block/live` (`tests/pins/live.rs`).
  Its row pages are `Notice` (`/notices/{announcement}`, for anyone, over the
  announcements' `[public]`), `TaskSheet` (`/tasks/{task}/sheet`, `Print`) and
  `ParcelLabel` (`/labels/{parcel:number}`, by a counter); the golden's are a vehicle's
  in `recipes/page/rows`, made by `tests/pins/row.rs`.
  Its tasks keep up to three `attachments` and its announcements a `picture`; the golden's
  are a vehicle's photos and manual and a receipt's scan, in `recipes/crud/files`, made by
  `tests/pins/file.rs`.
  Its `LoanPayment` is a calculator, on the page `LoanCalculator` (`/loan`, for anyone, `Public`).
  Its `Notices` is a feed of the announcements (`/api/v1/notices`, two to a page, and
  `/feeds/notices.xml`), whose `[public]` is their title, body and urgency; the golden's is
  a vehicle's `Stock`, in `recipes/feed/golden`, made by `tests/pins/feed.rs`.
  Its `SendParcel`, a button on a parcel whose body its spec `sets`, and `FinishTask`, a form on a
  task that writes a note too, are its actions; the golden's are in `tests/pins/action.rs`, and
  those with a declared body in `recipes/action/does` (`tests/pins/does.rs`). `AskAboutNotice` is a
  visitor's question on a notice, kept as an `Inquiry` (whose crud, for admins, has no form for a new row,
  and whose seed `Inquiries` the audit makes one by) and thanked by the notification `Thanks`, to an address; the golden's is `AskAboutVehicle` in `recipes/page/rows`.
  Its `Digest`, `SendDigests`, `SendDigest`, `TaskDigest` and
  `ServerTiming` are from `tests/pins/part.rs`, with bodies that work
  together: `digests:send` queues a job a user, and `queue:work` mails it.
  Its `Notes`, `Announcements` and `Samples` are seeds (`Samples` of every type a seed takes), whose owner is
  `trial@example.test`; the golden's are in `recipes/seed/golden`, made by `tests/pins/seed.rs`.
  Its `TellOverdue`, daily at 01:30 in Europe/London, a time the clocks there both skip and repeat, tells
  who has tasks due by the day that ended there; its scenarios run over both nights, in 2021, before
  any other scenario's tasks. The golden's `CountSales`, in America/Chicago, is in
  `recipes/notification/inbox`, beside `SweepStock` in UTC.
  Its `SendReminders`, daily at 07:00, queues `DueReminder`, mailed and kept in the inbox,
  for each user with tasks due by the day it runs for; `DueReminder`'s words are its spec's. The
  golden's declared notifications are in `recipes/notification/words` (`tests/pins/words.rs`).
- The nav is `src/page/nav.rs`, generated: the app's cruds' lists, the modules', and the
  app's own pages for a signed-in user. A link has
  the `icon` and the `group` of its spec; `ui/nav-list.html` draws those with no
  group first, then each group under its heading, a module's under the module's
  name. A page for anyone has no link. The account and the sign-out are in the
  header's user menu, not in the nav (`signOut` in `account.ts`).
- An icon is a name of lucide's (`crates/views/src/icons.txt`, written by `just
  icons <version>` from `lucide-static`). `ui/icons.html` is generated with those the
  app's specs and components name (`@icons`), and no other.
- The theme is `data-theme` on the document, set by `resources/views/page/look.html`
  before the body, so a page never flashes. A component takes the look's colors
  (`bg-base-100`, `text-base-content`): the audit draws every kind light and dark, and a
  contrast it cannot measure is a fault, so no words stand on an image.
- A `Button` is as wide as what it says. `wide` fills what it stands in.
- What a handler says of what it did goes with its redirect:
  `Message::done("Saved.").after(Redirect::to(path))` (`src/page/messages.rs`, generated, a
  module's too), flashed under the session key `message`. `draw` reads it into `Shared` as
  `said`, and the layouts `App` and `Public` draw it under the page's heading with
  `ui/messages.html`, an `Alert` of its tone (`done`, `info`, `warning`, `error`), once. The
  crud, its files, an action and the members page say theirs. A write Tessera sent that no
  answer came back to is said in the same place by `elements.js`, which takes
  `tessera:indeterminate` from Tessera; a visit that fails is left to the browser. A part dropped because
  its page was left is no fault: `elements.js` cancels Tessera's `tessera:error` for it alone.
- A page's title is `title` in its spec, or its `label`, which is also the nav
  link's text.

## The comparison's inputs (`crates/parity`)

`ignibyte-parity` freezes what a comparison of this engine with another one stands on, runs the frozen
cases on this one, and holds two engines' runs to each other. It runs no other engine, and never says
that a comparison passed. It is this repository's own tool: no recipe writes it, and no app has it.

- `ignibyte-parity freeze --profile <toml> [--repo <name>=<git folder>]… --out <file>` reads Git objects
  alone, with no checkout and no fetch. `profiles/rust.toml` pins the trial's commit, its counts, its
  locks, and each input that is `absent`, with why and the ticket that owns it.
- A later revision is `--at <name>=<commit>`, and local files are `--overlay <name>=<folder>`. Both need
  `--parent <manifest>`, which is made again from its sources first. That link is to one manifest: it
  proves nothing of what that one came from.
- `ignibyte-parity compare <old> <new> [--profile <toml>]` exits 0 when each case is `current`, 1 when one
  is not, and 2 when it refuses, and then no case has a word. `stale`: a file of the case, or one it
  imports however far, differs. `held`: its own files are the same, and something all cases share differs,
  is absent or unresolved, or was not read again. With no `--profile`, or with local changes, `held` is
  the best there is.
- A profile's pins must hold at every revision: a lock that no longer names its package is refused.
  An import that cannot be followed for certain (`import(…)`, `require`, a missing file) is refused, by
  file and line.
- An existing file is never replaced. A profile with `private = true` writes to a folder of this checkout
  that git ignores and that is mode 700, and nowhere else. **No private profile, path or name goes in
  this repository**: say "another engine".
- The pins are `crates/parity/tests/pins/`, over the fictional engine of `planted/complete/`, whose
  README names each commit. A new refusal gets a branch there or an edit in `planted/refused/`, and a text
  whose line ends matter goes in `breaks.toml`, in escapes. `planted/compare/` and the
  goldens are written by `IGNIBYTE_GOLDEN=write cargo test -p ignibyte-parity`. The pinned commit and
  `golden/rust-6722175.json` do not move with the trial: a later state is a manifest beside it, as `rust-trial-2.json` is.

### A copy of the trial to compare on (`ignibyte-parity trial`)

It makes disposable copies of the trial at the frozen commit. `trial cases`, below, runs the frozen cases on them. `S` is a set's folder, given whole, and `C` a copy's name.

- `begin --fixture trial-1` (or `trial-2`) makes a set in `var/tmp/`, builds once and prints `S`; it alone runs cargo and npm, offline. `make S C --start
  seeded|users|migrated [--clock stopped|running]` makes a copy: a PostgreSQL container of its own with no network, a role, a database, storage, mail, a clock and users.
  Then `status`, `seed`, `act`, `run`, `advance --to`, `contract`, `round`, `snapshot [--against start]`, `scan <folder>`, `reset`, `remove [--stopped]`, and `end S`. Exit 1 is a
  difference or an act that failed, 2 a refusal that changed nothing.
- **Never remove a copy by hand, by a name, a label or a pattern.** Each act that writes first holds the record, docker and the instance to each other, by the whole id. A fact that is due
  and missing or different is a refusal, and no option overrides it. What cannot be owned is left, and told in `var/tmp/parity-trial-records/<id>.jsonl`. Read it before you do anything else.
- A kill of the tool ends neither docker's client nor cargo. The client holds a log of the copy and cargo one of the set, so `remove` and `end` are refused while either runs: wait, and
  ask again. An instance that is just starting is refused too (`it did not answer`).
- The app's server and its commands go by the copy's clock, and so does a round's node. PostgreSQL and the browser keep the host's. The fixture lists each reader that does.
- `fixtures/trial-1/` and `fixtures/trial-2/` never change: a new starting state is a new folder beside them, with its row in `fixture.rs` (`Kept`) and its manifest in `golden/`, which is built into the tool.
  `trial-2` is a commit with files laid over it (`[[changed]]`: path, mode `100644`, SHA-256, Git object), which are read from the checkout, or from Git once it has moved on. A run of it says `laid over the commit`, and is never called the commit's. `inputs.sha256` is made with `git cat-file` and `sha256sum`, never by the tool.
- The gate has no docker lane for it. The pins hold the judging; **a change of `src/trial/` that touches docker, a process or a removal needs the live checks again** (ticket 125's V-1, V-2 and V-8).
  Three copies at most are up at once, and none while the gate runs.

### A run of the frozen cases, and two engines' runs held to each other

`crates/parity/RESULTS.md` is the format, `ignibyte.results/1`, for a writer in any language, and the rules of the join.

- `trial cases S --out <new folder> [--control] [--after <folder>]` runs the 74 cases once, on copies that it makes of the set `S` and removes: 73 in one round, and the one that moves the clock in a round of its own. The
  folder is private, and gets a line for each thing as it is known, so a run cut short is read as that. **No attempt is written over**, and none is repeated to make a case green: a later one names the one before it (`--after`).
  `--control` runs a few cases with one planted failure and one stop. A run counts in a join only beside one.
- `results <folder>` reads a run, and refuses one that does not agree with itself: a verdict that its steps, its errors or Playwright's own report deny, a retry, a case twice, a file with other bytes. Exit 0 is all passed.
- `join --one <manifest> [<run>] --other <manifest> [<run>] [--control <run>]… [--case <name>]… --out <private file>` says `matched`, `differs` or `unverified` of each case. **`matched` is no pass**: a reviewer gives that. What
  cannot be compared is `unverified`, by name.
- **What both sides leave unsaid is no agreement.** The conditions and the identities a run must tell are `CONDITIONS` and `OWN` in `src/join.rs`, its kinds of effect `RECORDS` in `src/trial/effects.rs`, and what it may leave
  out `ASIDE` beside them. A new kind of effect goes there, in `RESULTS.md`, and in a pin of a pair with the same count and another value.
- What a case said and changed is cleaned in memory before it is written, and what a command said comes through a pipe and never a file, for it may hold a mail and its link. Never loosen `scan.rs` to let a text through.
- The app, its commands and node have the copy's clock, and the browser and PostgreSQL the host's. A case that joins the two may fail by that alone: say so as a hypothesis, unless it was seen.
- **A change of `cases.rs`, `reporter.cjs`, `watch.cjs` or `round.rs` needs a live control and a run again** (ticket 126's V-1 and V-2): no pin starts a browser. A run is of the program that made it, whose hash it names, and a
  later reader must say the same of it.

### A run of one change, and what a gate is enough for

- `ignibyte-parity workflow project <app> <run> --out <private file>` writes a run as `ignibyte.workflow/1`, `read [--from <app>]` holds one to itself or to
  its native record, and `compare` names where two differ. `crates/parity/WORKFLOW.md` is the format, for a writer in any language. That an exchange agrees
  with itself does not show where it came from: only `--from` does. No text a person wrote is in one, and `independence` is always `not established`.
- `ignibyte-parity receipt <gate log> --receipt <file> [--for milestone] [--claim <proof>]` says what a gate is enough for: its tree, HEAD, lanes and tools, and each Kani
  and Lean claim with what it assumes and leaves out (`RECEIPT.md`). A new proof needs its row in `claims.toml`. A log of two gates is refused, and a feature's begins with its
  `delivery:` lines, which agree with its receipt. **Its limit:** the first seventeen lanes print the same in either gate, so a log
  whose lanes were taken from another under the right header and seal cannot be told from a true one.

## Which engine a project is of (`crates/project`)

`ignibyte-project` reads and writes `.ignibyte/project.json`: a project's id, its engine, the exact release and tools, and the lock's hash. `crates/project/CONTRACT.md` is the
contract, for a reader in any language. It is installed nowhere, no recipe writes it, and it runs no program.

- `read [<dir>] --provider <json>…` finds the nearest project and holds it to its release and its lock; `--tool <name>=<file>` holds a program too, and `--root <dir>` a lock that is
  the release's. `record <dir> --provider <json> [--known <json>]…` writes the file once, after the engine's own creation. `relock <dir> --was <sha256> --provider <json>…` takes a
  lock that changed, when the engine's packages did not. `provider --profile <toml> --revision <commit> --lock <file> [--build <name>=<file>]… --out <file>` makes a release's
  document. Exit 2 is a refusal: one word, what to do, and nothing changed.
- One recognition (`marks.rs`) serves all three. `catalog.json` holds the marks that are always looked for, today our own engine's, so one release alone records its project and a tree
  of two engines is refused with either one's. The marks of `profiles/rust.toml` are the same, which a pin holds: the first lines of `src/page/draw.rs` and `src/routes/shell.rs`.
- **No other release is ever used in a missing one's place**, and a project names no program to run.
- A writer removes a pending file only when its bytes are those its name tells, or it is empty. Anything else is someone's and stays, and a refused writer removes nothing.
- A new file is moved into place by `renameat2` with `RENAME_NOREPLACE` (rustix, for std has no such call), so it never has two names. A document larger than a reader takes, 64 KiB for a
  project's and 1 MiB for a release's, is refused before anything is touched.
- serde alone takes a list of values for a struct, and `{"word": null}` for an enum. A field that is one is read with `document::object`, `objects`, `sets` or `word`: a new field too.
- `fixtures/contract-1/` never changes once another engine reads it: a new version of the contract, or of the catalog, is a new folder beside it. A new refusal gets its word, its row in
  `CONTRACT.md` and a case. **A change of `write.rs` needs the live check again** (ticket 128's V-6, `test-2/v6.py`): no pin kills a writer.
- **No private profile, mark or name of another engine goes in this repository.** The cases' other engine, `clay`, is fictional.

## One release's programs, whatever `PATH` holds (`crates/pair`)

`ignibyte-pair` keeps releases of `ignibyte` and `ignibyte-gates` side by side, and runs a program of exactly one. It is installed nowhere and no recipe writes it. The hooks of a recorded app call it, or `crates/platform`, which has the same hook.

- `install --prefix <dir> --provider <json> --tool <name>=<file>…` puts a release at `<prefix>/<engine>/<commit>/`, whole or not at all. `list`, and `where` and `run` with `--project <dir>` or
  `--release <commit>`, prove it: `run … -- <arguments>` becomes the program, by its absolute path, with the same process id. `remove --release <commit>` takes one away. The prefix is always given.
- The release is the one the project is recorded with, by `ignibyte-project`'s `read`, or the one named. In a recorded project the two must agree. **There is no default, no newest, and no other in a missing one's place.**
- Both programs are held to the release's document before either starts, and the document to its own hash, which is its name. A document must name exactly the pair, though 128's contract allows fewer or more.
  Whether a program may be started is asked of the system, never read from one bit of its mode.
- **No name authorizes a deletion or a write.** A file here is written with no name (`O_TMPFILE`) and gets one when it is whole, so a killed call leaves no part of a file, and what is cut short is someone else's. A leftover is
  deleted only when every entry has the release's bytes and one name; else all of it stays.
- Refusals are the words of `crates/project/CONTRACT.md`, exit 2. After the start the exit is the program's own. `--root` among the arguments is refused, for it would lead away from the project that was proven.
- `hook guard|after --prefix <dir>` is what a recorded app's hooks ask, in Claude Code and in Codex. It proves the record and both programs, and **not the lock**: an agent that adds a crate changes the lock, and must still be able to mend it.
  The guard refuses with exit 2 and the reason; `after` starts nothing and says nothing.
- The machine names it to a client, by two whole paths in the environment the client is started with: `IGNIBYTE_PAIR`, the program, and `IGNIBYTE_RELEASES`, the folder. There is no default, and **an app with anything named `.ignibyte` never falls back to `PATH`**. One with nothing of that name asks `PATH`, as before.
  An app whose hooks an older release wrote asks `PATH` too, recorded or not: `discover` says so of it (`path`), and `ignibyte make:workflow` or `regenerate` of a newer release writes today's.
- **A change of how it writes, moves or deletes needs the live kills again** (ticket 129's V-6, `test-1/v6.py`): no pin kills a writer. The pins' engine, `reed`, is fictional, with scripts for programs.

## A request for a project, answered by its own release (`crates/adapter`)

`ignibyte-adapter --prefix <dir>` reads one JSON request and prints one answer: `discover`, `create`, `scaffold`, `build`, `check` and `workflow`, each by the programs of the exact release the project is recorded with. `crates/adapter/PROTOCOL.md` is
the contract, for a caller in any language. It is installed nowhere, and no recipe writes it.

- A refusal has one word, and `effect` says whether anything was written (`none`, `read`, `written`): a caller that asks again must know. `started` has each program, its arguments and what it said.
- Before anything is started, `scaffold`, `build`, `check` and `workflow` hold the request, the record, the lock and both programs, and that no link in the project leads out of it, in `target`, `storage`, `public/build` and `node_modules` too, for there tools write.
- `discover` asks the engine's tools their versions when `prerequisites` is given: a tool that ends well and says nothing is a fault. It holds the record and both programs, **tells how the lock is and refuses nothing for it**, and does not look through the project for links. `create` has no lock to hold until the app is made: it holds the release and that the place is free, and that no link of a given `starter` leads out of it, for the
  release's copy follows links.
- **A path of a project is read by `ignibyte_project::within`, never by a joined path**: a folder on the way may be a link to another app. `discover` says `unreadable` of hooks behind one. And a path that a tool names is held to the project before it is opened, not after.
- **A program is given the variables the protocol names and no other.** A `SCENARIO_DATABASE_URL` left in a caller's environment would empty another project's database. A new variable goes in `surroundings.rs`, `PROTOCOL.md` and the pin.
- `offline` needs a `starter`, and tells npm not to ask for a newer npm, which it does even when it is offline. No pin can see that: a change of what is started offline is tried under `strace`.
- `build` tells a program only when nothing of the project changed meanwhile, a file changed and put back too.
- `fixtures/adapter-1` has a request and its answer for each operation and each word, written by the pin (`IGNIBYTE_GOLDEN=write cargo test -p ignibyte-adapter`). Its scripts stand for `ignibyte`, cargo and npm: print there what the real ones print.
- **A release's document is made from `trial/Cargo.lock`**, and a new app names the same packages (`crates/platform`, below). An app made by a release from before that takes the newest `laravel-vite-rust` that fits, and `create` ends in `unrecorded-after` when it is newer than the document's.
- After `make:module`, which adds a crate, the lock is another: `ignibyte-project relock` before the next operation.

## One command for every engine (`crates/platform`)

`ignibyte-platform` is installed under the name `ignibyte`, in a folder that is always given (`install --home <dir>`). `new <folder> --flavor <flavor>` makes a project by the application flavor that is named (`--engine` is the same option, and records say `engine`), once its release was qualified here; every other word goes to the exact
release the project is recorded with, from any folder of it. `crates/platform/README.md` has the words, the folder and what another engine's owner gives. It is installed nowhere on this machine, and no recipe writes it.

- **Never put it before our own `ignibyte` in `PATH`**: in an app with no record it refuses each word but its own.
- `build`, `check`, `scaffold` and `flow` are one request to the engine's adapter (`crates/adapter/PROTOCOL.md`). The Rust engine's is this program itself. Another engine's is a program of its owner's, held to the bytes it was installed with, and without one its projects are known and nothing is started for them (`adapter-missing`).
- **A release is never replaced by another, nor an engine by another.** `configure --flavor --release` says what makes *new* projects, refuses a release that is not qualified, and never moves a project that is there.
- **To be installed or chosen is no leave to make a project.** `qualify <folder> --flavor rust --starter <dir>` makes a real project and sees it through the six operations by itself: a page with a name drawn in that run, which the built program has to answer with, and all sixteen checks by name.
  `qualified/rust/<commit>.json` keeps what was seen, with the native tools, the compiler, the browsers and cargo's settings, and `new`, `configure` and a raw `create` hold all of it again. An updated tool ends it until `qualify` runs again. `flavors` lists what is offered, and why one is not. A project that is there is asked none of it.
- A qualification is for local development on that machine. Its seal finds an edit and is no signature, for the record is its owner's file. Only Rust has a procedure: an adapter that answers `ok` qualifies nothing, and a script is refused. Never plant a case that passes.
- **`qualify` makes the database that it empties, and can be given none**: a `postgres:18` container of its own with no network, told in `intent.json` before docker is asked and looked at right before `check`. A run that is cut short may leave it: README, "What a cut run leaves", and never by a name or the label alone.
- **A request that may write has a line in `operations/` before anything starts** (`ledger.rs`). One whose outcome nobody knows is open, and nothing more that writes starts in that project (`unsettled`) until `reconcile <id> --as done|not-done --because` settles it. Only what never started is settled by what is seen: files that are the same show nothing of a database.
  The same request by the same `--id` is told its outcome and never done again. When a request begins and how it settles is `crates/proofs/src/ledger.rs`'s five laws. A release's program started by its path, `ignibyte-adapter` among them, and a client's hooks are not held.
- The exit is 2 only when nothing was written. Once `qualify` has its folder, or a request that may write was handed on, a failure is a 1 (`Fault::begun`), unless the answer itself says that nothing was written.
- `unqualified`, `unsettled`, `id-taken` and `not-done` are this command's words. `CONTRACT.md` and `PROTOCOL.md` have none of them, so a v1 reader stays right.
- What an adapter says is not taken for so: an answer that was done has the project's whole identity, as its record has it, and a new project is read again from the disk.
- `install` holds every place it would write to before it writes the first, and leaves what is not its own. A leftover is taken up only when all in it is the release's, byte for byte.
- `env` prints the lines for a client's shell. **Limit:** inside a project below cargo settings of someone's, `doctor` says that a qualified release is not; it means a new project in that place. `doctor` asks each engine for its own tools (`prerequisites` of `discover`) and looks for no other's.
- **A release's document is made from `trial/Cargo.lock`.** A new app names each engine package that the framework asks for loosely (`laravel-vite-rust`, in `recipes/app/recipe.toml`) at the version of that lock, which a pin holds: move the two together.
- `fixtures/platform-1` is what was said before a release had to be qualified, and never changes. `fixtures/platform-2` is written by the pins (`IGNIBYTE_GOLDEN=write cargo test -p ignibyte-platform`), and its `changed.json` names each step that says something else, and why: one that differs and is not there is red. Both have scripts for programs and a fictional engine, `clay`, and are no evidence of a real one.
- A change of `install`, `new` or a hook needs its live check again (ticket 131's V-1 to V-4). **So does one of `qualify.rs`, `probe.rs`, `database.rs`, `qualified.rs`, `work.rs`, `raw.rs` or the ledger** (ticket 195's V-1, V-3 and V-5), and one of what the recipes that `qualify` runs take or write, or of the list of checks: no pin sees those. One cargo at a time there too, a word that asks for a version counted, and no cargo is ever killed.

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
