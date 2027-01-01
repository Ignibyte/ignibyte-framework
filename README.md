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

## Status

Bootstrapped on 2026-12-05. This repository has its own build workflow:
`/work`, then `/pipeline:plan`, `/pipeline:code`, `/pipeline:test` and
`/pipeline:document`, then `/commit`. A delivery is one ticket, or a feature of
several adjacent ones, with one gate. In Test the agent verifies what it
built by using it, and records what it saw. The gate is `bin/gate.sh`: `--feature`
for an ordinary delivery, and `--diff`, every lane, for the one that ends a section
of the roadmap and for a release. The guard is `.claude/hooks/guard.py`.

The layer is whole: recipes, gate, workflow engine, drafts. What is done and what
is next is in `docs/planning/roadmap.md`. Start a session with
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
Laravel model (`src/models/note.rs`), the create migration and a snapshot of the spec. The
spec is then the file to edit: `ignibyte regenerate` writes an alter
migration for what changed and rewrites the generated files. It refuses a
change that would lose data or break a table with rows: a removed field
without `--allow-drop`, a renamed table, a counter for a field that is there, a field added as required with no
default.

`ignibyte make:shell` writes what every page stands on: how a page is drawn
(`src/page/`), sign-in and sign-out through Laravel's auth (`/sign-in`,
`/sign-out`, `/account`), a `user:create` command, one layout with named regions
(`resources/views/layouts/`), the component library
(`resources/views/components/ui/`, over [daisyUI](https://daisyui.com)'s classes),
and the home and error pages. All of it is generated, so `regenerate --check`
holds the library as it holds a model. What opens (`Menu`, `Tooltip`, `Dialog`,
`Confirm`) and what shows one part at a time (`Tabs`) do so in the browser's own way,
by keyboard and with scripts off. The recipe also needs a few lines in files
the app owns, such as the call to its routes in `src/routes/web.rs`; it puts each
beside a line it expects to find, and the check names one that is gone.

Rust draws every page, whole, from a template. In the browser
[Tessera](https://github.com/Ignibyte/tessera), one file of 42 KB compressed that is
served as it was released, asks for the regions a link or a form changes and puts them in
place. With no script the same links and forms load whole pages. There is no
JavaScript framework, no second server and no data sent to a page that it does not
show. npm builds the stylesheet and runs the checks in a browser; a running app
needs neither.

A handler says what it did with the redirect it answers with ("Saved.", "Grace is
turned off."), and the next page shows it once under its heading, with Tessera or
without. When a write Tessera sent gets no answer, the page says in the same place that
it may have been saved.

A component is one template whose first comment says what it is for and declares
each thing it may be given, and the gate holds every call to that. A page comes
from a recipe, never by hand.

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
with the nearest ones it has. An icon a draft
has, `<i data-lucide="truck">`, is kept.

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
`[[untold]]` with a reason. `make:product` lists what the shell wrote, and a run's plan is
held for what the app has and the model leaves out. It fails for what a capability uses and the app
does not have, and for a rule no scenario shows. `ignibyte check` runs it,
so an app with no model is red. The trial's model is `trial/product/`.

Each scenario is a browser spec in the app, `tests/product/<capability>/<scenario>.spec.ts`,
written once with the model's step names for the app to fill in. The names
are typed from the model, so a spec that falls behind does not compile, and
the trace is red for a step nobody wrote. What more than one scenario does is a
function of `tests/product/shared.ts`, which is the app's. `ignibyte scenarios` builds the
app, empties the database `SCENARIO_DATABASE_URL` names (never the app's
own) and runs them all, and `ignibyte check` runs it.

### Every page is audited

`ignibyte audit` opens each page of the app's surface in a browser as a guest, as a user
with no role and as a user of each role. A page that is for them opens, light and dark, and
the audit is red for:

- an element that breaks a rule of WCAG 2.1 A or AA, named with the page, who opened it, the
  rule and, for a contrast, the two colors and what was measured;
- a region its layout requires that is missing, one that is there twice, and one the
  layout has not;
- a page that answers an error, throws one, cannot be opened, or is drawn for another user.

A page that is not for them is held to what they are due: a 403 with the app's error page for
a user whose role may not open it, the sign-in page for a guest, and the page marked
`#[laravel::auth::page(home)]` for a signed-in user at a page for guests. The address each is
sent to is held too. A 403 counts only when the page opened at that same address, on that
same row, for someone it is for: a refusal comes before the row is read, so an address with
nothing at it gives one as well.

It runs on the scenarios' database, which it empties for each of these users so that the rows
are their own, and `ignibyte check` ends with it. A crud's page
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

Before a change is planned, the agent reads what the app already says of it. A reading
belongs to an open run, so the run is started first:

```bash
ignibyte wf start set-deposit
```

Then the agent asks for its sources, in a call that holds this command and nothing else: no
pipe, no redirection and no second command.

```bash
ignibyte wf read --for "set a locker's deposit from its page" \
    entity:Locker/deposit capability:let-locker recipe:make:action
```

It prints the field, the scenarios, the rules, the sections of `docs/` and the recipe by
address, a page at a time. Printing a page is not enough. Once the call is over and the page
has come back, the agent names it in a call of its own, with the name that came with the page,
and only then drafts:

```bash
ignibyte wf read --took <name>
```

A page that was lost, cut, piped away, or read by another agent or in another run counts for
nothing. An early draft in `product/` or `specs/` meets one of two answers:

- The first write of a file with the client's file tools, or any use of `ignibyte make:spec`,
  `make:capability` or `make:rule`, is refused before anything is written. A file there that
  already differs from the commit the run began from may still be edited with those tools, so
  that a draft can be repaired.
- One that a shell command writes gets through. The hook sees the call before it runs, but may
  not recognize that it will write a draft. The draft is noticed after the call, and
  `ignibyte wf pass` holds the plan for it as `late`.

An edit that is let through excuses nothing: `ignibyte wf pass` still judges the plan. To mend
a late draft, read its sources again and name each page, then raise the decision's `revision`
and write again any scenario that came too early.

The spec then says what it makes of each source:

```toml
[[decision]]
id = "deposit-floor"
revision = 1
says = "The new form refuses what the full form refuses."
because = "keeps"
from = ["entity:Locker/deposit"]
states = { min = "12.50" }
holds = ["scenario:set-deposit/below-the-floor"]
```

At `plan`, `ignibyte wf pass` holds a source that is unread or undecided, a decision written
before its source came back, one whose source has changed since, and one that states another
value than the source has. A limit that is kept needs a scenario that tries the limit itself
and the first value past it, and at `code` the scenario's spec must use both. Each hold names
the command that mends it, in the same run. An upgrade that only regenerates files asks for
nothing.

At the commit, the guard and `ignibyte wf wall` read each cited passage of the app again from
git, in the commit the run began from or in the new one, and refuse a decision whose passage
is in neither as it was decided on. Two things git cannot show. What a recipe says belongs to
the installed `ignibyte` and is in no commit, so it is not read again. And that a page came back
is what the client's hooks reported at the time: the wall checks that the record's order fits,
and takes the report itself on trust.

This shows what reached the agent and in which order. It does not show that the agent
understood it, or that the source was its reason. What a program cannot judge, such as
prose, a role, or a value a scenario mentions and never posts, is printed `for review` and is
yours to read. An app whose client runs no hooks cannot pass a plan that needs a source.
Replace `ignibyte` and `ignibyte-gates` together: an older one cannot read the new records.

A page of `docs/` that you write says which files each of its sections explains, right
under the section's heading:

```markdown
## How long a hold lasts

<!-- explains
src/services/hold.rs
-->

A held vehicle is kept for 24 hours.
```

`ignibyte wiki record docs/holds.md` writes git's hash of each file beside its path. When
a file's bytes change, by an edit, a patch, a command or a generator, both clients run
`ignibyte wf after` once the call is over, and the agent is told the file and each section
that explains it. The section is then owed new words: a sentence, a list item or a cell the
pages did not have before the file changed. A new hash, a new layout, a heading, a comment,
other words of last month's, or a change in another section is no update. `ignibyte wiki
check` says what is owed at any time, and `ignibyte check` runs it.

From `code` on, `ignibyte wf pass` waits for each of those sections, and for a section on
each file the run added or changed that no page explains; `--because` waives neither. A
file a recipe writes is not asked for, and its spec is. The guard judges what is staged as
the commit it would make, so stage in one command and commit in the next, and the wall
judges each commit the same way. An app takes this up as it goes: a file no page names is
left alone until it changes, and once a page names one, no commit can let all of them go.
Whether the new words are true is for whoever reviews the change.

The run's record keeps digests of what the pages were seen to say, and never the words, so
a draft you take out again stays out of the commit. A short sentence can be guessed from its
digest: keep secrets out of drafts all the same.

What no command saw cannot be told: when a file changes twice with no hook, check or pass
between, words written for the first change count for the second. Both clients see each
change as it is made when their hooks run. What `ignibyte` keeps for
itself is in `target/ignibyte/`, which git ignores, so a client whose sandbox keeps `.git`
read-only, as Codex's `workspace-write` does, runs `wiki record` and `wf pass` as it is. Only
the commit needs `.git`, where the guard also makes a copy of the index to judge what is staged,
and deletes it.

### A rule, the tests that show it, and a guide

`ignibyte wiki revise` writes the wiki's revision, `docs/wiki/revision.jsonl` and `docs/wiki/rules.md`: each rule of the
product with the lines that say it, and the tests that passed on the app as it is. The same commit gives the same
bytes. A guide for the app's users, or for whoever runs it, is made from it:

```bash
ignibyte make:guide KeepNotes --about "How a person keeps notes." --for user --capability keep-notes
ignibyte wiki revise
ignibyte wiki revise --check
```

The parts between `begin ignibyte guide` and `end ignibyte guide` are the revision's, with each example as its scenario
does it, and every other line is yours. An app that has a revision or a guide keeps it current. When a rule moved, an example's
scenario is gone or somebody edited one of those parts, `ignibyte wf pass` holds Document and Complete, and
`ignibyte check` and the wall refuse it. The record of a hold has the page and the line. An
example's name is in it only when the product had that scenario as the run began; a name that a draft made up is printed and not kept.

A spec made with `--review` waits for somebody else before it completes. `ignibyte wf review ask` prints the lines
they accept or refuse it with. A decision is of the app, its promise and its pages as they were asked of, and whatever changes
after it needs another. The program cannot tell who typed a decision, so none of them shows that somebody looked.
The hook refuses an agent's own decision.

`ignibyte wf wall` judges what was committed, from git alone. A commit that
changes the app must carry a completed run that began from the tree before it
and passed on the tree it has, with the spec it was planned with. A skipped
phase, an unfinished run, an old run used again and a record that lost a line
are each refused. A run that an older `ignibyte` completed is held to the rule of
its day for which files count, and to all the rest. `ignibyte wf wall --since origin/main` holds each commit
about to be pushed. A record can still be forged by whoever can commit, so run
the wall together with `ignibyte check` and `ignibyte scenarios` on a machine
the agent does not own.


A page may also begin as a draft. `ignibyte make:vibe <Name>` begins one in
`vibe/<Name>.html`, or takes in a file built elsewhere with `--from`: plain HTML,
any markup, any Tailwind class, with sample words written out. A draft is no part
of the app and needs no open run. `ignibyte vibe check` names each line that
cannot be rebuilt and what to do there, and the classes the page will not keep.
`ignibyte make:page <Name> --vibe` then writes the page's spec: each element
becomes the library's component for it, by rules. What the library has none for,
as a chart or a picture, is an element with `data-component="<Name>"`, and goes
into `resources/views/components/app/` as it was written. The same draft always
gives the same page, and the page's spec keeps the draft's SHA-256. When the draft
changes, run the same command again.

`ignibyte vibe likeness` holds each such page to its draft. It draws both in one
Chromium, the page as the running app serves it on the scenarios' database, and
leaves the two pictures in `target/likeness/`. The page is alike when it has the
draft's words, headings, links, buttons, fields, tables and pictures, in the
draft's order; when each stands where it stood to within 6 % of the content's
width and height; and when no more than 10 % of what is drawn in either picture
has nothing near it in the other. Colors are not compared: the page has the app's.
`ignibyte check` runs it. A page that has moved on to its own data leaves its
draft behind: take `vibe` out of its spec.

Every new app has two skills for this, the same for Claude Code and for Codex.
`vibe-page` is for whoever builds the page: write the draft, run `ignibyte vibe
check`, open a pull request with the draft alone. `vibe-intake` is for whoever
takes it in: a run in which the page gets its capability, its scenario and its
likeness check. `bin/new-app.sh` works both in a fresh app on every full gate,
with the two drafts in `crates/vibe/golden/`.

### A page is composed

A page's spec names its template, its layout and the components in each region.
`ignibyte regenerate` writes the template from it, stamped with its recipe, its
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
page is given; a string may hold one in braces, `"{path}/{row.id}"`. What it may read are the
fields of its handler's struct, and the gate refuses a name nothing gives it. A spec holds no code. What no
component does is a component of the app's, `ignibyte make:component`, and that
file is the one part written by hand. A region the layout has not, a component the
app has not, and a prop the component's own file does not name are each refused,
by region and component, with nothing written.

What belongs to many pages is a block, `ignibyte make:block`: a component,
what the server reads for it, and a spec that says which pages, which region
and which roles. A page is named by its route (`/cars/{slug}`) or by the path of its
spec (`/cars/{vehicle:slug}`). `regenerate` puts it into every page that matches, one made
later too, and the server sends its data to whoever may see it and to no one
else. Where it stands is in code, and nothing of it in a database.

A block that is slow to read does not hold its page: `load = "after"` in its spec
sends the page first and then the block, `load = "visible"` waits until its place is
scrolled to, and `height` is the pixels held for it. `refresh = "30s"` reads the block
alone again on that clock, while the window is looked at. Each is asked for at the
page's own address, so the page still says who may see it, and its handler runs again
each time. With no script, the place has a link that opens the page with the block in it.

`live = ["Task"]` in a block's spec (`--live Task`), or `live` after a dashboard's
panel, draws the part again whenever a row of that entity is written, by anyone,
with no reload. A trigger in the database counts each entity's writes, and the page
keeps one stream open that says which parts changed; the part is then asked for at
the page's address, as `load` asks for it, so the reader sees only what they may.
The stream carries no data of a row. It ends within a second when the reader may no
longer see any part on it, and within a minute when they sign out.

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
  with the row as it is, naming each field that changed since it was opened.
  Above the fields, "What you had typed" shows each value you sent that
  differs from the row as it is now, to copy from.
- A create form sent twice, by a second press or a lost answer, makes one row,
  and both answers lead to it. The form's key is kept for a day. Two forms
  opened apart make two rows, though they say the same. If the text is another,
  or the row is gone, nothing is written: the form comes back with your text and
  a new key.
- A failed validation shows each error at its field and in a summary of
  links above the form, with what was typed. A text that is too long is kept
  whole and refused, not cut.
- A value its column cannot hold is refused by a rule, before the
  database: a `string` past its length, an `int` past 32 bits, a `decimal`
  past its precision, and a `bigint` past 2^53 - 1, since a row reaches
  the page as JSON.

Most files a recipe writes whole begin with an `@generated` line. When a file
without that line stands where one of those would go, the command names it and
changes nothing. An output that carries no such line, such as a JSON document or
Tessera's own script, is not checked this way and is written over.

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

What the business has one of, such as its settings, is an entity with one row:

```sh
ignibyte make:entity Setting --single --read user --write admin \
    --field "name:string:80=The Lot" --field opens:string:40:optional
ignibyte make:crud Setting
```

Its migration writes the row, with each field's default, and a check keeps it
the only one. Its crud is a page at `/settings` and a form at `/settings/edit`,
and nothing to create or delete. Code reads it with `setting::current()`, once
a request however often it asks.

An admin adds people on a page of its own:

```sh
ignibyte make:members Staff --access admin
```

It lists the app's users at `/staff`, searches them and narrows them to a role, and its
form invites one with a name, an email and a role. The person is mailed a link, signed
for a day, where they choose their own password; the link works once, and a new
invitation ends the one before. Each member has a page, `/staff/{id}`, that turns them
off, which signs them out of every session at once, or on again with a new invitation, and
changes their role. A role form is refused, with what is there now, when the member's role is
another than the form opened with; turning off one who is off, or on one who is on, changes
nothing and says so. The last who may open the page stays on, with a role that may. Whoever may open the page may give any role, so
it is for named roles alone.

A field may name a member of the staff, such as the salesperson of a sale:

```sh
ignibyte make:entity Sale --field "salesperson:reference:User" --field "price:decimal:10,2" \
    --read user --write sales-manager --delete admin
```

Its form offers the users who have one of the app's roles, by name; a list shows the name and
filters by it. A member turned off stays on the rows that name them.

A dashboard is a page of panels, each a number or a chart over one entity's rows:

```sh
ignibyte make:dashboard Overview --icon chart-column \
    --panel "sold count of Sale during month:sold_on good up" \
    --panel "revenue sum:price of Sale by month:sold_on" \
    --panel "on_lot days:arrived_on of Vehicle only status:in_stock" \
    --panel "by_make count of Vehicle by make"
```

`sold` is this month's sales beside last month's, `revenue` a column for each of the last
twelve months (a month with no sale is a zero), `on_lot` the average days a car in stock has
waited, and `by_make` a bar for each make. Every panel of a page is read at one moment, so a
number and its chart always agree, and each has a link that reads it again by itself. A chart
says in one sentence what it shows, and has its numbers in a table too. Who may open the page
must be able to read the rows it counts, and to see every field it adds up.

A panel may count the days the reader chooses instead:

```sh
    --panel "sold_then count of Sale during range:sold_on" \
    --panel "revenue_then sum:price of Sale by month:sold_on during range:sold_on"
```

The page then begins with a form of two dates, this month until someone picks others, and
the range is in the address, so a link shows the same numbers. A chart over a range has a
column for each of its months, up to 24.

An entity's rows may be a feed for another system, as JSON, as XML, or both:

```sh
ignibyte make:feed Stock --about "The cars for sale, for the sites that list them." \
    --entity Vehicle --field make --field model --field price --filter make \
    --json-path /api/v1/vehicles --xml-path /feeds/vehicles.xml --per-page 24
```

A feed is for anyone, so it gives only what the entity's `[public]` lets anyone see, and
of that only the fields it names. The JSON is paged and filtered; the XML holds to a
schema written beside the spec, whatever a field holds. A bad parameter is 400 and a
missing row 404, each in the feed's own format, and a read of what has not changed is 304.

A field may keep files, one or a set:

```sh
ignibyte make:entity Vehicle --field name:string:80 \
    --field "photos:files:jpg,png,webp:largest(8mb):most(12)" \
    --field "manual:file:pdf:largest(20mb)" --read user --write admin --delete admin
```

The row's page shows each photo, and the manual as a link, and offers who may write the
row a way to add one and to remove each. The kind is read from the file's bytes, so a text
file named `.jpg` is refused, as is one too large or a thirteenth, each at its field with
nothing kept. A file is given back only to who may read its row, with a range when one is
asked for, and it goes when the row does.

A page may be about one row, which its path names:

```sh
ignibyte make:page Car --path '/cars/{vehicle:slug}' --access anyone
ignibyte make:page Bill --path '/sales/{sale}/bill' --layout Print --access admin
```

`Car` finds the vehicle whose `slug` is the address's segment, and `Bill` the sale whose id
it is. A signed-in user sees the row as its crud's page shows it, and a row that is not
theirs is not there. Anyone sees what the entity's spec says they may, and nothing else:

```toml
[public]
fields = ["make", "model", "year", "price"]
when = "status"
is = ["in_stock"]
```

A sold car, then, is 404, drawn in the page's own layout. A page for anyone stands in
`Public`, which shows the app's name and nothing of whoever is signed in; `Print` is a page
with nothing on it but what it holds. Printed, every page is black on white, with no nav
and no button.

A field may say what its values are to be, and who sets it:

```sh
ignibyte make:check Vin --about "A VIN whose check digit is right."
ignibyte make:entity Vehicle --field "stock:string:40:counter(L-,5)" \
    --field "vin:string:17:check(Vin)" --field "year:int:min(1900):max(this_year+1)" \
    --field "price:decimal:10,2:min(0)" --field "contact:string:120:email:lower" \
    --field "sold_at:datetime:app:optional" --read user --write user
```

- `min` and `max` take a number, or the year the post is read in, with a number
  added. `lower` keeps a text in lower case. `pattern`, a regular expression for the
  whole text, is written in the spec.
- `email` holds a string to an address, and types it in the browser's control for one.
- `required_if(status,blocked,paused)`, on an `optional` field, makes it needed while
  the enum `status` of the same form has one of those values. The form says so under it.
- `check` names a function of the app's, `src/checks/vin.rs`, which `make:check`
  writes once. It refuses every value until you write it.
- `app` is for a field only the app's code sets: its pages show it, no form has it,
  and a posted value for it is ignored.
- `counter` is a number the database gives, each once: `L-00001`, then `L-00002`.
  Added to a table with rows, it numbers those too.

A refusal is said at its field, with what was typed still there.

A crud writes one row. What writes more than one, such as a sale, is an action:

```sh
ignibyte make:action RecordSale --about "A vehicle is sold." --on Vehicle --access sales \
    --write Sale --write Vehicle --field customer:reference:Customer --field "price:decimal:10,2"
```

Its button is on the vehicle's page and leads to its form; one with no `--field` is a button
alone, and one with no `--on` is a page at a `--path`. Its spec,
`actions/record_sale.action.toml`, says which rows it is for:

```toml
[when]
field = "status"
is = ["on_lot"]
says = "It is sold already."
```

You write its body, `src/actions/record_sale.rs`, and nothing else. It is given the vehicle and
the customer, locked, in a transaction. What it writes is written together, or not at all when
it refuses, and a refusal is said at the field it names with what was typed still there. A form
sent twice is done once. Until you write it, it refuses.

What runs by the clock is a job with a schedule, in UTC, or by the clocks of a zone it names:

```sh
ignibyte make:job SendReminders --about "Reminds each user of their tasks due that day." \
    --schedule "daily at 07:00"
ignibyte make:notification DueReminder --about "Tasks due by a day." --via mail,app
```

The job is given the moment it runs for, and judges by it, so `jobs:run send_reminders --for
2026-12-01T07:30:00Z` is the first of December's run, done by hand. A job is queued once for a
moment, however many times it is asked. `schedule:list` says when each runs next, in UTC.

On the app's own database queue that holds when the connection drops too. `job_runs` keeps a
claim for each moment, and a trigger on `jobs` writes the job's id into its claim as the job goes
in, or leaves out a second one. The schedule asks once more after an error; a fault that lasts is
an error in the log, and `jobs:run <job> --for <moment>` asks again when it is over. The trigger
reads a mark that the schedule alone gives, so a job your own code dispatches, for the same
moment too, is queued, and so is one sent again by `queue:retry`. Four limits:

- Only putting a job on the queue is held to once. A worker that dies runs its job again, so a job's body
  should bear a second run.
- A notice for the inbox that is queued has a key, and the same delivery run again keeps one notice. That
  does not cover a notice sent without the queue, one an older program queued, or a job of yours that
  runs again and sends anew: those may be kept twice. An app from before gets the column
  `inbox_items.key` by `ignibyte regenerate`. Apply the migrations before you start the new program and
  its workers.
- On Redis, SQS, another database or another table than `jobs`, the claim is written first and no
  trigger ties the two: a lost reply may leave a moment with no job, or with two.
- An app with a schedule from before gets the column and the trigger by `ignibyte regenerate`, as
  one migration. Migrate first, then start the new program: until then the new one queues no
  scheduled job and says why, while the old one runs on the new table as before. Claims from before
  count as queued.

A daily or a weekly schedule may end with a zone, as `daily at 18:00 America/Chicago`. The job then
runs at 18:00 there in summer and in winter, and its code checks no hour. On the day the clocks go
forward over its time, it runs as much later; on the day its time comes twice, it runs the first
time alone.

A notification `via` `app` is kept in the inbox, `/inbox`, which its user alone reads; opening
one reads it and goes where it leads. Queued, a mail that fails is tried again, kept with its
reason in `queue:failed`, and sent again with `queue:retry`.

A field is `<name>:<type>[:<arg>][:<rule>]…[:optional][=<default>]`. The types are
string, text, int, bigint, decimal, bool, date, datetime, enum, reference
and json. `--dry-run` (with `--json` for a document) prints what a command
would write and writes nothing. `ignibyte make:entity --help` lists the
rest.

### When the connection to the database drops

Laravel Rust sends a statement again, once, when the connection drops outside a transaction. If only
the reply was lost, the statement runs twice. The rows a recipe's code adds stand in a transaction,
where nothing is sent again:

- The reply to the `INSERT` is lost: the row is rolled back, and the app answers with an error.
- The reply to the `COMMIT` is lost: the row is there, once, and the app answers with an error all the
  same, as it cannot know. Look before you send the form again.

Yours to guard: a `create!` in code you write (`db::transaction`, as the recipes do), and a job you
dispatch, whose row in `jobs` Laravel adds outside any transaction, so that it may be queued twice.
An update or a delete that ran twice leaves the right rows, and may answer that the row had changed
or was gone.

## Layout

- `crates/recipes`: `ignibyte-recipes`, the recipe engine and the
  `ignibyte` command. A recipe is a folder under `recipes/`, embedded in
  the binary: its `recipe.toml`, its templates and its golden. The pins in
  `tests/pins/` hold each recipe to its golden; `just goldens` rewrites
  them.
- `crates/gates`: `ignibyte-gates`, the detectors the gate runs. It may read
  the recipes crate; the recipes never read it. `ignibyte-gates markup <app>`
  names an HTML tag in a Rust string, HTML outside `resources/views/`, and a value
  printed where it could be read as code. `ignibyte-gates views <app>` names a
  template that does not compile, reads what nothing gives it, or gives a component
  a prop it has not. `ignibyte-gates scaffold <app>` names a file no recipe wrote in a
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
- `crates/vibe/`: the rebuild of a draft, HTML in and the components of a page's
  spec out, with no I/O: the reader, what each Tailwind class says, the rules for
  each element, the app's own components taken out, and the verdict on a page's
  likeness.
- `crates/views/`: what a template says: its pieces, the props a component
  declares, the regions a layout marks, and lucide's icons.
- `crates/parity`: `ignibyte-parity`, what a comparison of this engine with another one
  stands on. `freeze` reads the inputs a profile names from Git objects and writes their
  manifest: each file by its hash, each case with the files it imports, and by name each
  input nobody has supplied. `compare` says which cases of one manifest are `stale`, `held` or
  `current` in another. `profiles/rust.toml` and
  `golden/rust-6722175.json` are of this repository's trial, and a pin makes the second again
  from the history, so `cargo test` needs a full clone. `trial` makes disposable copies of the
  trial for a comparison to run on, each with a PostgreSQL container, storage, mail, users and
  clock of its own, starts them from the committed rows of a fixture, `trial-1` for the frozen
  trial or `trial-2` for the same trial moved to Laravel Rust 0.7.0, and resets or
  removes one only when every fact shows that it is its own. `trial cases` runs the frozen
  product cases once on such copies and keeps what each did, `results` reads that, and `join`
  holds two engines' runs to each other (`RESULTS.md`). It runs no other engine, and a case it
  calls `matched` still needs a reviewer to pass it. `workflow` writes a run of one change in a
  format that another engine can write too (`WORKFLOW.md`), and `receipt` says what a gate's log
  and receipt are enough for, and what each proof leaves out (`RECEIPT.md`). No app gets any of it.
- `crates/project`: `ignibyte-project`, which engine made a project, by which exact release
  and tools, and on which lock. `CONTRACT.md` is the contract and `fixtures/contract-1` its
  cases, for a reader in any language. It reads a project, records one, or takes a changed
  lock, and else refuses with one word and leaves the project as it was. It runs no program,
  and never takes another release for one that is missing. Nothing installs it yet.
- `crates/pair`: `ignibyte-pair`, which keeps releases of our two programs side by side in a
  folder you name, and runs the ones a project is recorded with, whatever `PATH` holds. It
  proves both by their bytes before either starts, and removes one release without touching
  another. Nothing installs it yet either. Once an app is recorded, the hooks of its agent,
  in Claude Code and in Codex, ask `ignibyte-pair hook` in place of the `ignibyte` in `PATH`:
  start the client with `IGNIBYTE_PAIR` and `IGNIBYTE_RELEASES` set to whole paths, or its
  guard refuses each call and says why.
- `crates/adapter`: `ignibyte-adapter`, by which another program asks for a project to be
  found, made, grown, built, checked or worked, with one JSON request and one answer
  (`PROTOCOL.md`, with an example of each). It uses the release the project is recorded with
  and no other, and says of a refusal whether anything was written. Nothing installs it yet.
- `crates/platform`: one `ignibyte` for every engine, installed only into a folder you name.
  `ignibyte new shop --engine rust` makes a project and records it. After that `build`, `check`,
  `scaffold`, `flow` and each word of the engine's own go to the exact release the project is
  recorded with, from any folder of it, whatever `PATH` holds. `doctor` says what is wrong and
  what to do, and `configure` keeps the browser and the release for new projects. A release or
  an engine that is missing is a refusal, and no other takes its place. It is not to go before
  the `ignibyte` of an app that has no record. Its [README](crates/platform/README.md) has the
  words and what the owner of another engine has to give.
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
  `laravel-rust` pinned at exactly 0.7.0 and a strict content security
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
