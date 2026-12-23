# Laravel for Rust Application

This is a Laravel for Rust application. Its pages are Laravel's templates, drawn on the server, with Tailwind and daisyUI.

<!-- @generated:begin ignibyte agents -->
## Building with Ignibyte

This app grows through `ignibyte`, and this section comes before the rest of this file and before every skill: they say how Laravel Rust works, and `ignibyte` says how this app is built.

- Say what the app is for first: `ignibyte make:product`, then `ignibyte make:capability` for each thing it does. `ignibyte trace` is red for a page, a route, an entity, a block, a job or a command that no capability uses (a capability's `--use block:<Name>` names a block), and for what a capability uses that the app does not have.
- Each scenario of a capability is a browser spec in `tests/product/`. Write what its steps do; `ignibyte scenarios` runs them on the database `SCENARIO_DATABASE_URL` names, which each run empties. `ignibyte scenarios <capability>[/<scenario>]…` runs those alone, and `--repeat <n>` runs each `n` times, to find one that passes only sometimes. A scenario has 30 seconds; one that needs more says so in its spec, `test.setTimeout(60_000)`. `ignibyte make:capability` writes the first one; for a refusal or an edge, add a `[[scenario]]` to the capability's file and run `ignibyte regenerate`. What more than one of them does is a function of `tests/product/shared.ts`, which each imports. They are what proves the app. `cargo test` runs Laravel's own two tests, on a role that may create a database; no check asks for it, so make no database server for it.
- Work each change as a run: `ignibyte wf start <name>`, then `ignibyte wf pass` at the end of each phase, which runs that phase's checks and says what holds it. At `plan`, tell the change in `product/` and run `ignibyte make:spec <name>`; at `code`, build it; at `document`, write what a reader needs. `ignibyte wf status` says where the run is.
- A page of `docs/` explains the app's files, section by section, and is mended by whoever changes one, in the same change. Right under a section's heading stands `<!-- explains`, each file it explains on a line of its own, and `-->`; write the paths, and `ignibyte wiki record <page>` writes a hash beside each. When a file changes, each section that names it is owed new words. You are told which after the call that changed it, and `ignibyte wiki check` says it at any time. Settle and format the code first, then read the file again and say in each of those sections what is so now, in words it did not have, and record the page. A new hash, a new layout, a comment or another section is no update, and neither is `--because`: `ignibyte wf pass` waits from `code` on, and so does the commit. A file you add or change that no section names is owed one: a spec, a seam or your own code, and never a generated file, whose spec is what you name. When one section takes the place of another, a line `was <page> "<heading>"` in its marker says so. `docs/wiki.md` is generated and explains nothing.
- A spec asks who may see the change, who may change it, which fields are private and more. Answer each from what you were asked, with `by = "request"`, or decide it and say `by = "assumed"`. Show whoever asked for the change what you assumed before you build on it, and again when you are done.
- A field is seen by everyone who may read its row, unless its entity's spec says `read = ["<role>"]`: then the server sends it to those roles alone, in lists, pages, forms, filters, orders and totals. Say it only where the answer about private fields does.
- What the business has one of, such as its settings, is an entity with one row: `ignibyte make:entity <Name> --single --read <who> --write <who>`, each field with a default. Its crud is a page and a form at its own path, and code reads it with `current()`, once a request.
- A row that must never be deleted, or edited, for what it is, such as a sold vehicle, is kept by a `[[guard]]` of its entity's spec: `on = ["delete"]`, `field`, `is` and `says`. The database is asked in the statement that writes.
- What writes more than one row, such as a sale, or asks for a write no form of a crud makes, is an action: `ignibyte make:action`, on an entity's row or at a path of its own. Its body runs in a transaction with its rows locked, and is the only part you write. Which rows it is for is `[when]` in its spec, and whose (the rows a field names the user in, with roles that may run it on any) its `[mine]`; what it says when done is its `done`. A field `reference:User` asks for a member of the staff. A visitor's form on a row, such as a question about a car, is an action `--access anyone` on an entity with a `[public]` and a page for anyone by its id: that page offers it, it is posted only on a row the `[public]` keeps, and ten times a minute an address at most. A mail to someone with no account is `make:notification … --to address`, sent to a `Recipient`.
- What stands on many pages, such as who is online, is a block: `ignibyte make:block`, with the pages, the region and the roles in its spec. Never put it into each page. One that is slow to read loads after its page, `--load after` with a `--height`, and one that changes while it is looked at is read again, `--refresh 30s`, or, when what it shows is an entity's rows, as they are written, `--live <Entity>` (a dashboard's panel: `live` after it).
- The people who use the app are added on a members page: `ignibyte make:members <Name> --access <role>`. It mails each person a link where they choose their own password, and a member's page turns them off, which signs them out at once, or on again, and changes their role. Never write a form that sets a user's password, or a sign-in check of your own.
- A page of numbers and charts is a dashboard: `ignibyte make:dashboard`, a `--panel` for each, which counts, adds up or averages one entity's rows, by month or by a field, this month beside last, or over the days the reader chooses (`during range:<date>`); `label` and its words title a panel. Never write a query of your own for one.
- A field that names a member of the staff, such as a sale's salesperson, is `<name>:reference:User`: forms offer the users who have a role, by name, and a list shows and filters by them. An action takes one too, `--field "to:reference:User"`, for a member its form asks for, such as who a task is handed to. `[only.to]` in its spec holds that member to roles, with `field = "role"`, `is = ["salesperson"]` and `says`, why another will not do: the form offers those alone, and its post is refused for any other. That is who may be chosen; who may run it is `access`. Who posted it is `user` in its body, and needs no field.
- A page about one row names it in its path: `ignibyte make:page Car --path '/cars/{vehicle:slug}'`. What anyone may see of a row, signed in or not, is the `[public]` of its entity's spec; such a page stands in the layout `Public`, and one to print in `Print`. For a signed-in user, `--show <field>[=<label>]`, once for each, says what the page shows, of the row and of a row it refers to (`--show customer.address`): it then needs no crud, and shows nothing else, so a document handed to a customer shows only what is theirs. With no crud, give the entity an `example`, a command of the app's that makes rows and prints the id of one last, so the audit can open the page. A list anyone may open, such as a storefront, is `make:list … --access anyone` over an entity with a `[public]`: it lists the rows the `[public]` keeps and uses only its fields. A file field in the `[public]` is shown on the row's page for anyone, and given back under it. Never write the query of a row's page yourself.
- A file a row keeps, such as a vehicle's photos, is a field of its entity: `--field "photos:files:jpg,png:largest(8mb):most(12)"`. Its crud's row page adds, shows and removes them; `:write(<role>,…)` keeps adding and removing to those roles of the row's writers. Never store or serve a file in code of your own.
- Rows another system reads, such as the cars for sale as JSON or XML, are a feed: `ignibyte make:feed`, over an entity's `[public]`. Never write a handler of your own that answers JSON or XML.
- What runs by the clock is a job with `--schedule`, in UTC, or by a zone's clocks when a daily or weekly one ends with its name (`daily at 18:00 America/Chicago`): never an hourly job that checks the hour. It is given the moment it runs for, and `jobs:run` runs it by hand for another. Never write a `#[schedule::tasks]` of your own. A notice a user reads in the app is a notification `--via app` (or `mail,app`), kept in their inbox.
- Commit a completed run on the branch it began on, in one commit with its record. Stage it first, in a command of its own, then `git commit -m <message>` in the next: what is staged is judged as the commit it would make, so `git commit -a`, a path after `git commit`, and `git add` in the same command are refused. Make no branch of your own unless you are asked for one.
- The hooks refuse a write the phase does not allow, and a commit no completed run made. The reason names the way on. Do not look for a way round.
- A file that measures the app, such as `package.json`, `Cargo.toml` or this one, changes only in a run whose spec names it: `--ruler <path>`.
- Build a capability with its command, never by hand: `ignibyte --help` lists them. Then edit only the files the command calls a `seam`. Where no recipe makes what you need, or one is wrong, say so in `GAPS.md`, which may be written at any time. A page of the app's own is let go with `ignibyte remove:page <Name>`, never by deleting its files; `ignibyte regenerate` deletes what was generated for what is gone. `ignibyte handwritten` says what was written into each seam beyond what its recipe writes; a Markdown file at the app's top, such as one that keeps its report, is prose, written at any phase.
- What a handler says of what it did, such as "Saved.", goes with its redirect: `Message::done("Saved.").after(Redirect::to(path))`, from `crate::page::messages`. The next page shows it once, under its heading. Never put such a sentence in a page's own template, or flash a value of your own for it.
- Pages are templates, `resources/views/`, drawn on the server, and every one works with no script. A page's template is composed from its spec: the spec names the components of each region, and a component's props are in the comment at the top of its file. A handler answers with `page(Struct)`, and the fields of its struct are the names the template may read. Tessera, `public/tessera/tessera.js`, replaces the regions of a page that a link or a form changes; write no script of your own for it.
- A page may begin as a draft, `vibe/<Name>.html`, written in any markup, which needs no run. The skills `vibe-page` and `vibe-intake` say how one is written and how it becomes a page.
- Never edit a file whose first lines say that `ignibyte` generated it. Change its spec, in `entities/` or `pages/`, and run `ignibyte regenerate`.
- After a route, a command or a page changes, run `cargo build` and `ignibyte surface`.
- Before work is done, `ignibyte check` passes. It names what is wrong and the command that fixes it. It ends with `ignibyte audit`, which opens every page as a guest, as a user with no role and as a user of each role, on rows it makes: a page is held, light and dark, to WCAG 2.1 A and AA for each of those it is for, and must answer 403, or lead a guest to sign in, for the rest. No setting turns a rule off, so mend the component it names, or the `access` of the spec. That a page opens for each role needs no scenario.
<!-- @generated:end -->

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware.
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — Database migrations.
- `resources/views/pages/` — The pages' templates; `components/` and `layouts/` beside it.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck the scenarios' specs: `npm run types:check`
- Lint and format them: `npm run check` / `npm run check:fix`
- Build the stylesheet: `npm run build`

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `ai-sdk` — AI agents, tools, structured output, streaming chat, conversations, embeddings, media generation, classification, and AI fakes.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
