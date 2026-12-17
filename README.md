# Ignibyte Framework

The core of the Ignibyte framework. Ignibyte is the layer an agent builds
Laravel Rust apps through, and that holds the agent to the method.

[Laravel Rust](https://github.com/laravel/rust-framework) provides the
framework: HTTP, the models, the queue, auth, mail, views and the rest.
Laravel's own agent skills teach an agent how to write a Laravel Rust app.
Ignibyte adds the part that enforces:

- **recipes**: one `ignibyte make:*` command for each capability. Each has
  a golden, the seams an agent may edit, and a detector that refuses a
  hand-built copy;
- **spec-driven entities**: one TOML spec for each table. It drives the
  model and the migrations;
- **generated pages**: templates built from one component library, which Rust
  draws. Rust holds no markup;
- **the gate**: the detectors, the proofs, the scenarios and the browser
  suite. A
  commit needs a green gate on that tree;
- **the workflow engine**: plan, code, test, document and complete, with
  frozen specs and a record of the checks it ran. Its laws are proved, not
  only tested.

Ignibyte continues Rustal (`Ignibyte/rustal-nextgen`, closed 2026-12-05),
which is the reference and the source of parts.

> **The branch `views`.** React and Inertia are taken out (TICKET-062), and the
> pages come back as Laravel's templates with Tessera, a ticket at a time
> (TICKET-063 to 070, `docs/planning/intake/INTAKE-pages-drawn-by-rust.md`). Until
> then `ignibyte` refuses `vibe` and `make:vibe`, and names the ticket that brings them back. What
> this page says of those, of the library, the browser suite and the lanes
> `likeness`, `app` and `browser` is how they are at the tag `react-final`.
>
> What is back: `ignibyte make:shell` writes how a page is drawn (`src/page/`), the layout,
> sign-in and sign-out, the account, home and error pages, all as templates, and Tessera, which
> replaces a page's regions in place. Every page works with no script too. The component
> library is back, one template a component in `resources/views/components/ui/`, each with its
> props declared and every call held to them; so are `look.toml`, `ignibyte look own`, and the
> suite's audit and visual baselines. `make:page`, `make:layout`, `make:component` and
> `make:block` are back too: a page's spec is composed into its template. `make:crud`,
> `make:form`, `make:list` and `make:members` are back, a module's crud too: every form, list and
> edit works with no script, and with one a list narrows as it is typed in. An entity with
> `nav = false` has no link of its own, for when a page of the app's lists it. And a moment is typed in the browser's time zone and posted in UTC.
> `ignibyte new` is back as well: an app has no React, no Inertia and no package of theirs, and
> npm only builds its stylesheet and runs its checks in a browser.

## Status

Bootstrapped on 2026-12-05. This repository has its own build workflow:
`/work`, then `/pipeline:plan`, `/pipeline:code`, `/pipeline:test` and
`/pipeline:document`, then `/commit`. In Test the agent verifies what it
built by using it, and records what it saw. The gate is `bin/gate.sh`, and
the guard is `.claude/hooks/guard.py`.

The trial is done and the layer is under way (`docs/planning/roadmap.md`,
Phase 2). The recipe engine and four recipes are in: `ignibyte
make:entity`, `ignibyte make:shell`, `ignibyte make:crud` and `ignibyte
make:page`. So are the first detectors (`ignibyte-gates`) and the
rules a page is held to. The trial's exit review is
`docs/planning/research/trial-exit.md`. Start a session with
`docs/planning/handoff.md`.

## The `ignibyte` command

Run it in an app, or name the app with `--root`:

```sh
ignibyte make:entity Note --field title:string --field body:text \
    --field owner:reference:User --owner owner
ignibyte make:shell            # once: sign-in, the layout, the library
ignibyte make:crud Note        # the entity's list, show, create, edit, delete
ignibyte make:page Reports     # a page of the app's own, at /reports
ignibyte regenerate            # after an edit to a spec
ignibyte regenerate --check    # exits 1 and names each file that is behind
ignibyte surface               # surface.jsonl: the app's routes, commands and pages
```

`make:entity` writes the spec, `entities/note.entity.toml`, and from it the
Laravel model (`src/models/note.rs`), the create migration, the TypeScript
type of a row (`resources/js/types/note.ts`) and a snapshot of the spec. The
spec is then the file to edit: `ignibyte regenerate` writes an alter
migration for what changed and rewrites the generated files. It refuses a
change that would lose data or break a table with rows: a removed field
without `--allow-drop`, a renamed table, a counter for a field that is there, a field added as required with no
default.

`ignibyte make:shell` writes what every page stands on: sign-in and
sign-out through Laravel's auth (`/sign-in`, `/sign-out`, `/account`), the
signed-in user as the shared prop `auth.user`, a `user:create` command, one
layout with named regions (`resources/js/layouts/`), and the first
components of the library (`resources/js/components/ui/`: shadcn's button,
input, label, card, alert and badge, and `field`, `stack` and
`page-header`). All of it is generated, so `regenerate --check` holds the
library as it holds a model. The recipe also needs three lines in files the
app owns, such as the call to its routes in `src/routes/web.rs`; it puts
each beside a line it expects to find, and the check names one that is
gone. It does not run npm: it refuses, with the `npm install` line, while
`package.json` lacks a package the library imports.

It also writes the home and error pages, and the rules every page under
`resources/js/pages/` is held to (`resources/js/lint/pages.ts`, wired into
`vite.config.ts`): a page imports only Inertia, the library, a layout, its
crud's file and the generated types, renders no HTML element, and passes no
`className` or `style`. A page comes from a recipe, never by hand.

`ignibyte surface` writes `surface.jsonl`, what the app answers: one JSON
line for each route, each console command and each page, read from the
app's own built binary. Commit it; `--check` exits 1 naming the first
line that is behind, and the gate's `surface` lane runs it on the trial.

### The look: ours, or the app's

`ignibyte new shop` has the base look: a sidebar with the nav in groups, which on a
phone is a drawer; a header with the page's title, the theme and the user's menu;
and a footer. A visitor picks light, dark or the system's, and the choice is kept.

`look.toml` sets the look's colors (`[colors]`, and `[dark]` for a dark page), its
radius, its font, the logo, and how a page is drawn until its visitor picks
(`theme`: `system`, `dark` or `light`). `ignibyte regenerate` writes them:

```toml
look = "base"
theme = "dark"
radius = "0.5rem"

[colors]
primary = "#0060ae"

[dark]
primary = "#66b0ee"

[logo]                           # files of public/, by their address
light = "/logo.svg"
dark = "/logo-dark.svg"          # the light one when left out
```

An icon is named as [lucide](https://lucide.dev/icons) names it: `icon = "truck"`
in an entity's spec or a page's, for its nav link, and in the `props` of a `Button`
or an `Icon`. `group = "Sales"` beside it puts the link under that heading; a
module's links have the module's name. Both are also options, `--icon` and
`--group`, of `make:entity`, `make:page`, `make:list` and `make:form`. The app
has the drawings of the icons it names and no other, and a name lucide has not is refused
with the nearest ones it has. An icon a draft takes from `lucide-react` is kept.

`ignibyte new shop --look own` starts from the same files, as the app's: the
components, the layout and the stylesheet are yours to change, and
no command writes over them. `ignibyte look own` makes the same of an app that has
the base look. The recipes' pages stand on those files in both, so
`ignibyte check` is red when a component, one of its props or a region of the
layout that a page needs is gone.

### What a list does

An entity's spec may say how its crud lists its rows, and a page of `make:list`
has the same table in its own spec, with the `entity` it lists:

```toml
[list]
columns = ["number", "make", "price", "status"]
search = ["number", "make"]                  # every string and text when left out
filters = ["make", "status", "price"]        # see below
sort = ["number", "price"]                   # columns whose headers sort the list
totals = ["count", "sum:price"]              # of every row that matches
order = "created_at:desc"
per_page = 15
```

A filter is a choice for an `enum`, a `bool`, a `string` (the values the visitor's
rows have) or a `reference` (the rows they may see, by name), and the two ends of a
range for a number or a `date`. The list alone is asked for, 300 ms after the last
key or as soon as a choice is made. All of it is in the address, so a list can be
sent to somebody and Back leaves a search. A value in the address that cannot be
read is as if it were not there. Editing the table changes no column: run
`ignibyte regenerate`.

### What the product is for

An app says what it does in `product/`, in TOML, through three recipes:

```
ignibyte make:product --promise "Keeps a person's tasks." --audience "One person."
ignibyte make:capability finish-task --about "Take a task off the list." \
  --use entity:Task --use page:tasks/index --use "route:DELETE /tasks/{id}" --rule own-tasks \
  --starts /tasks --step "open the task" --step "delete it" --outcome "the task is not listed"
ignibyte make:rule own-tasks --says "A user sees only their own tasks." \
  --held-by scenario:finish-task/finish-task
ignibyte trace                 # the model against surface.jsonl, both ways
```

`ignibyte trace` fails for a page, a route, an entity, a job or a command
that no capability uses, unless `product/product.toml` lists it as
`[[untold]]` with a reason. It fails for what a capability uses and the app
does not have, and for a rule no scenario shows. `ignibyte check` runs it,
so an app with no model is red. The trial's model is `trial/product/`.

Each scenario is a browser spec in the app, `tests/product/<capability>/<scenario>.spec.ts`,
written once with the model's step names for the app to fill in. The names
are typed from the model, so a spec that falls behind does not compile, and
the trace is red for a step nobody wrote. `ignibyte scenarios` builds the
app, empties the database `SCENARIO_DATABASE_URL` names (never the app's
own) and runs them all, and `ignibyte check` runs it.

### Every page is audited

`ignibyte audit` opens each page of the app's surface in a browser, light and dark,
signed in or out as its route says, and is red for:

- an element that breaks a rule of WCAG 2.1 A or AA, named with the page, the rule
  and, for a contrast, the two colors and what was measured;
- a region its layout requires that is missing, one that is there twice, and one the
  layout has not;
- a page that answers an error, throws one, or cannot be opened.

It runs on the scenarios' database, and `ignibyte check` ends with it. A crud's page
of one row needs a row: the audit makes one through the crud's own form, with values
that fit the fields. When the app has a rule of its own that refuses one, the entity's
spec says what to give: `code = { type = "string", example = "P-100" }`. An entity
with no form names a command that makes a row, `example = "kinds:add One"`.

No option, setting or file of the app's turns a rule off.

`ignibyte make:spec <name>` says what one change ships and names the
capabilities it is for. From it and the model the recipe writes a record,
`specs/<name>.spec.jsonl`: each scenario as a requirement with what proves
it, the rules, and a SHA-256 of the whole. The record follows the model while
the spec is `open` and is frozen once it is `done`.

`ignibyte wf` works that change as a run: plan, code, test, document,
complete. `wf start <name>` begins one from the last commit, and `wf pass`
runs the checks of the phase it is at and records how they went, in
`runs/<name>.run.jsonl`. It never takes a result from its caller. Code that
changes after it passed holds every later phase until `wf reopen code`, and a
record with a phase missing or a line edited is refused. The laws are the
crate `crates/workflow` (`rustal_wf`), which does no I/O.

`ignibyte make:workflow`, which `ignibyte new` also runs, writes the hooks of
Claude Code and Codex. Both ask `ignibyte wf guard` before a write and a
command. It refuses a file the run's phase does not allow, a change to a file
that measures the app (`Cargo.toml`, `package.json`, a lint's or a format's
settings, the hooks) that the spec does not name in `rulers`, and a commit no
completed run made. Codex runs a project's hooks only once you have trusted
the project, and the hook itself with `/hooks`; until then it writes freely.
A hook helps an agent that forgot. It stops nobody who means to get past it.

`ignibyte wf wall` judges what was committed, from git alone. A commit that
changes the app must carry a completed run that began from the tree before it
and passed on the tree it has, with the spec it was planned with. A skipped
phase, an unfinished run, an old run used again and a record that lost a line
are each refused. `ignibyte wf wall --since origin/main` holds each commit
about to be pushed. A record can still be forged by whoever can commit, so run
the wall together with `ignibyte check` and `ignibyte scenarios` on a machine
the agent does not own.


A page may also begin as a draft. `ignibyte make:vibe <Name>` begins one in
`vibe/<Name>.tsx`, or takes in a file built elsewhere with `--from`: any markup,
any Tailwind class, sample data in the file. A draft is no part of the app and
needs no open run. `ignibyte vibe check` names each line that cannot be rebuilt
and what to do there, and the classes the page will not keep. `ignibyte
make:page <Name> --vibe` then makes the page: each element becomes the library's
component for it, by rules over the parsed file, and each component the draft
declares is moved into `resources/js/components/app/`, as is each block of the page with
code in it; the page's spec names them. The same draft always
gives the same page, and the page's spec keeps the draft's SHA-256.

`ignibyte vibe likeness` holds each such page to its draft. It draws both in one
Chromium, with no server and no database, and leaves the two pictures in
`target/likeness/`. The page is alike when it has the draft's words, headings,
links, buttons, fields, tables and pictures, in the draft's order; when each
stands where it stood to within 6 % of the content's width and height; and when
no more than 10 % of what is drawn in either picture has nothing near it in the
other. Colors are not compared: the page has the app's. `ignibyte check` runs
it. A page that has moved on to its own data leaves its draft behind: take
`vibe` out of its spec.

Every new app has two skills for this, the same for Claude Code and for Codex.
`vibe-page` is for whoever builds the page: write the draft, run `ignibyte vibe
check`, open a pull request with the draft alone. `vibe-intake` is for whoever
takes it in: a run in which the page gets its capability, its scenario and its
likeness check. `bin/new-app.sh` works both in a fresh app on every full gate,
with the two drafts in `crates/vibe/golden/`.

### A page is composed

A page's spec names its template, its layout and the components in each region.
`ignibyte regenerate` writes the React file from it, stamped with its recipe, its
spec and the spec's SHA-256, and nobody edits that file:

```toml
name = "Feedback"
path = "/feedback"
label = "Feedback"
access = "anyone"
template = "form"                # list, detail, form or plain
layout = "Focus"                 # the app's layout when left out

[[regions.aside]]
component = "Callout"
text = "Someone reads every message."

[[regions.main]]
component = "FormView"
props = { fields = { from = "fields" }, action = { from = "path" }, method = "post", submit = "Send", cancel = "/" }
```

A prop is a string, a number, `true`, `false`, or `{ from = "…" }`, something the
page is given; a string may hold one in braces, `"{path}/{row.id}"`. A plain page
says in `[given]` what its handler gives it. A spec holds no code. What no
component does is a component of the app's, `ignibyte make:component`, and that
file is the one part written by hand. A region the layout has not, a component the
app has not, and a prop the component's own file does not name are each refused,
by region and component, with nothing written.

What belongs to many pages is a block, `ignibyte make:block`: a component,
what the server reads for it, and a spec that says which pages, which region
and which roles. `regenerate` puts it into every page that matches, one made
later too, and the server sends its data to whoever may see it and to no one
else. Where it stands is in code, and nothing of it in a database.

`ignibyte make:page <Name>` gives the app a page of its own, for a
signed-in user or, with `--access anyone`, for anyone. It writes the
page's spec (`pages/<name>.page.toml`: its path, its nav label and who may
open it, and what it is composed of) and a handler, both the app's, written once.
The template, the route and the nav link are generated from the specs
(`src/routes/pages.rs`): edit a spec, then `ignibyte regenerate`.
`--path` and `--label` set the path and the label; they default to the
name in kebab case and in words.

`ignibyte make:crud <Entity>` writes an entity's list, show, create, edit
and delete for the user who owns each row, in two halves.

- **The app's half**, written once: the handlers in
  `src/http/handlers/<table>.rs` and the specs of four pages in
  `pages/<table>/`. Each fills the layout with a pattern component
  (`ListView`, `DetailView`, `FormView`).
- **The generated half**, rewritten by `regenerate`: in
  `src/crud/<name>.rs` the `Create` and `Edit` inputs with Laravel's
  validation rules, the fields as the pages show them, and the queries.
  Add a field to the spec and the form, the list and the row's page carry
  it with no handler or page edited.

What it holds:

- Every query is for one user, and a row another user owns is a 404.
- An edit posts the version of the row its form read. If the row changed
  since, nothing is written: the answer is 409 and the form opens again
  with the row as it is.
- A failed validation shows each error at its field and in a summary of
  links above the form, with what was typed. A text that is too long is kept
  whole and refused, not cut.
- A value its column cannot hold is refused by a rule, before the
  database: a `string` past its length, an `int` past 32 bits, a `decimal`
  past its precision, and a `bigint` past 2^53 - 1, since a row reaches
  the page as JSON.

It refuses an entity with a `json` field, or with a reference whose rows
have no required `string` to be named by: a form has no control for those.

Rows that are the business's and no one's own have no `owner`. Their
entity's spec says who may `read`, `write` and `delete` them, by role:

```sh
ignibyte make:role admin --about "Runs the lot."
ignibyte make:role sales --about "Sells from it."
ignibyte make:entity Vehicle --field vin:string:17 --field price:decimal:10,2 \
    --read user --write admin,sales --delete admin
ignibyte make:crud Vehicle
ignibyte make:page Payroll --access admin
```

A role is a file in `roles/`, and `user:create --role <name>` gives a user
one. Each route answers 403 to whoever its spec does not name, before the
request is read, and no page or nav offers what its route would refuse. A list
open to more than may read its entity is refused, and so is a reference that
would show a row's name to them.

An admin adds people on a page of its own:

```sh
ignibyte make:members Staff --access admin
```

It lists the app's users at `/staff`, searches them and narrows them to a role, and its
form adds one with a name, an email, a password and a role. The person signs in with what was typed. Whoever may open the page may give any role, so it
is for named roles alone. What else is done when someone is added, as a mail to them, is
written in its handler.

A field may say what its values are to be, and who sets it:

```sh
ignibyte make:check Vin --about "A VIN whose check digit is right."
ignibyte make:entity Vehicle --field "stock:string:40:counter(L-,5)" \
    --field "vin:string:17:check(Vin)" --field "year:int:min(1900):max(this_year+1)" \
    --field "price:decimal:10,2:min(0)" --field "contact:string:120:lower" \
    --field "sold_at:datetime:app:optional" --read user --write user
```

- `min` and `max` take a number, or the year the post is read in, with a number
  added. `lower` keeps a text in lower case. `pattern`, a regular expression for the
  whole text, is written in the spec.
- `check` names a function of the app's, `src/checks/vin.rs`, which `make:check`
  writes once. It refuses every value until you write it.
- `app` is for a field only the app's code sets: its pages show it, no form has it,
  and a posted value for it is ignored.
- `counter` is a number the database gives, each once: `L-00001`, then `L-00002`.
  Added to a table with rows, it numbers those too.

A refusal is said at its field, with what was typed still there.

A field is `<name>:<type>[:<arg>][:<rule>]…[:optional][=<default>]`. The types are
string, text, int, bigint, decimal, bool, date, datetime, enum, reference
and json. `--dry-run` (with `--json` for a document) prints what a command
would write and writes nothing. `ignibyte make:entity --help` lists the
rest.

## Layout

- `crates/recipes`: `ignibyte-recipes`, the recipe engine and the
  `ignibyte` command. A recipe is a folder under `recipes/`, embedded in
  the binary: its `recipe.toml`, its templates and its golden. The pins in
  `tests/pins/` hold each recipe to its golden; `just goldens` rewrites
  them.
- `crates/gates`: `ignibyte-gates`, the detectors the gate runs. It may read
  the recipes crate; the recipes never read it. `ignibyte-gates markup <app>`
  names an HTML tag in a Rust string, and TSX or HTML outside the frontend's
  folders. `ignibyte-gates scaffold <app>` names a file no recipe wrote in a
  folder only recipes write (pages, components, layouts, cruds, specs). The
  planted cases are in `planted/` and in the pins.
- `crates/workflow`: `rustal_wf`, the laws of a run, with no I/O. Kani proves
  them on this code, for a record of any length: a completed run passed every
  phase, in order, each on the promise that was planned, and each after code
  on the tree code passed on. The proofs are in `src/run/proofs.rs` and
  `src/area/proofs.rs`. Not proved: which area a path is in, and the record's
  hash chain; the recipes' pins hold those. `planted/` breaks each law once,
  and `just proofs` must see each break refused. It needs Kani 0.68.0: `cargo
  install --locked kani-verifier --version 0.68.0 && cargo kani setup`.
- `crates/proofs`: Kani's proofs of the pure code the recipes write into an
  app. It takes in the crud's `core.rs` template as it is: a row is its
  owner's alone and an id fits its column, for every number; an edit is
  written only to the version its form read, and a search loses its NULs
  alone, for text up to two bytes. It takes in the role recipe's `core.rs`
  too: a role may do what a spec names it for and nothing else, for up to four
  roles named. An app proves nothing again: its
  `generated` check holds its copy to the template. The queries around these
  decisions are not proved; the scenarios and the browser suite hold those.
- `crates/vibe/`: the rebuild of a draft, TSX in and TSX out, with no I/O: the
  reader over `oxc_parser`, what each Tailwind class says, the rules for each
  element, the components lifted out, and the verdict on a page's likeness.
- `lean/`: two models and what Lean proves of them, with no library but
  Lean's own. `Laws.lean` lists the claims. Of a run: a completed one's record
  has plan, code, test, document and complete passed in that order, on one
  promise and one tree, with nothing gone back on since code, whatever the
  record's length; and nothing follows it. Of a crud: no request of a user
  changes another's row, no answer depends on one, and of two edits that read
  the same version one is written. The Rust is held to the first by
  `table.txt`, every run the model can reach with what each event does to it,
  which `cargo test` tells again from the Rust. Of the second, Kani ties the
  two decisions; the generated queries are modeled and not proved to be the
  model. `lean-toolchain` pins Lean, which elan fetches (`elan-init -y
  --no-modify-path --default-toolchain none`).
- `Cargo.toml`: the workspace, its lints (`missing_docs`, `unwrap_used` and
  `expect_used` denied, `unsafe_code` forbidden) and its MIT license.
- `rustfmt.toml`, `clippy.toml`, `deny.toml`, `_typos.toml`: the policy the
  gate's lanes hold the tree to.
- `trial/`: the trial app, Laravel's starter (`laravel/rust`) with
  `laravel-rust` pinned at exactly 0.3.0 and a strict content security
  policy. The recipes write into it: its three entities, `Note`, `Sample`
  and `Task` (`trial/entities/`), are generated and committed, and the
  gate's `drift` lane holds them to their specs. `Note` and `Task` have
  cruds, at `/notes` and `/tasks`. It has the shell too: sign in at
  `/sign-in` as a user made with `target/debug/ignibyte-trial user:create
  <email> --name <name>` in `trial/` (the password on standard input).
  `just trial-setup`, then
  `just trial-serve` (127.0.0.1:8093).
- `tests/browser/`: the Playwright suite the gate's browser lane runs
  against the trial, under a guard that fails a page on a CSP violation, a
  console error, an uncaught error or a missing strict policy, and that
  counts the layout's regions on every page a test leaves open. It has
  three projects: `functional`; `audit`, which holds each kind of page the
  recipes write to WCAG 2.1 A and AA with axe; and `visual`, which holds
  each kind to its baseline in `visual/__screenshots__/`. The kinds are
  listed once, in `pages.ts`, and a census holds the list to the trial's
  surface: a page with no kind fails the suite. `just visual-update` is the only writer of a
  baseline, on the server only.
- `bin/`: the gate, the proofs (`proofs.sh`), the fingerprint, the environment, the upstream check,
  this project's PostgreSQL container (`db.sh`), the trial (`trial.sh`)
  and the check that this machine draws the baselines (`renderer.sh`).

Source `bin/env.sh` before any cargo command. The toolchain is
`rust-toolchain.toml`'s.

## Where it lives

- The repository: `Ignibyte/ignibyte_framework`.
- The working checkout: `/srv/stacks/ignibyte_framework` on the desktop server.

## License

MIT (`LICENSE`), decided on 2026-12-14 to fit Laravel's ecosystem.
Ignibyte's crates are used as Git dependencies first; nothing is published
to crates.io yet.
