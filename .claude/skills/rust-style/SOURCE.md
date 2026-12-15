# Sources of the rust-style skill

`SKILL.md` and `checklist.md` draw on two published guides, under the
constitution and workspace config. `rust-review/SKILL.md` draws on the second. This file names the sources and their
licenses, gives the precedence, and lists every rule dropped, every addition
taken or left, every conflict, and Rustal's exceptions.

## Google Rust Style Guide (primary)

- **Work:** Google Rust Style Guide, by Google.
  https://google.github.io/styleguide/rustguide.html
- **Version used:** `rustguide.md` on the `gh-pages` branch of
  `google/styleguide`, last commit `6bd108a` (2026-12-11), fetched
  2026-12-15. The skill was first made from `c775c0c2f7` (2026-10-24); "What
  the newer versions changed", below, is the difference.
- **License:** Creative Commons Attribution 3.0 (CC BY 3.0),
  https://creativecommons.org/licenses/by/3.0/
- **Use made of it:** this skill paraphrases and adapts the guide's rules.
  **Changes were made.** Rules are reworded as imperatives and numbered
  `RS-nn`; two rules that say the same thing are merged (G-36 and G-58); the
  guide's examples are replaced by examples in Rustal's own code; rules for one
  platform are dropped; and the testing, suppression, unsafe and documentation
  rules are replaced or narrowed by the Rustal constitution, as listed below.
  Each rule cites the Google rule it comes from as `[G-nn]`, numbered as in
  the digest made from the guide at the commit above. Google does not endorse
  this skill.

## BeautifulRust (secondary)

- **Work:** BeautifulRust, by Morgan Linton.
  https://github.com/morganlinton/BeautifulRust
- **Version used:** `main` at commit `3557764` (2026-12-10), read
  2026-12-15; first made from `58757ee8`.
- **Use made of it:** `rust-review/SKILL.md` adapts its `rust-review` skill
  ("The review skill", below). In `SKILL.md`, only the additions listed under "Taken" below, each cited
  as `[BR-n]`, where `n` is the item's number in the digest's list of 62
  additions Google does not cover. `[BR-§10]` is a rule from BeautifulRust's
  §10 that the list does not number. Nothing is taken from its `references/`
  digests, which paraphrase other guides under their own licenses.
- **License:** MIT. The copyright line and permission notice, verbatim:

```
MIT License

Copyright (c) 2026 Morgan Linton

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Precedence

1. The repository's `CONSTITUTION.md` and its workspace config (`Cargo.toml`
   `[workspace.lints]` and `[workspace.dependencies]`, `clippy.toml`,
   `rustfmt.toml`, `.semgrep.yml`, `bin/gate.sh`). In a site, the site
   repository's own.
2. Google's guide.
3. BeautifulRust, for the additions taken.

The operator's instruction (2026-10-28): "Lets build skills for the coding
agent that follow these guidelines. moreso google than the other. this will be
for when rustal is finished and also for the bot making it."

Again (2026-12-15), with both guides and `google/skills` named: "Decide if we
need both or just go with googles and add their skills." Decided: both, in one
skill, Google first. About thirty rules here come from BeautifulRust alone,
and two skills that disagree would leave the agent to choose between them.

Library and application code (G-02, G-03): nothing is published, so every
crate is application code, and the API rules bind on what another crate calls.

## What the newer versions changed (2026-12-15)

| Source | Change | Here |
|---|---|---|
| Google | `catch_unwind`'s exception for defense in depth is gone | RS-104 has none now |
| Google | Document a lifetime only when it carries a contract, under `# Lifetimes` | RS-84 |
| Google | `# Safety` docs on unsafe abstractions | none: unsafe is forbidden (RS-87) |
| BeautifulRust | `missing_assert_message` in its table | on |
| BeautifulRust | `exhaustive_enums` in its table | off: nothing outside the workspace uses these crates (RS-94 by hand) |
| BeautifulRust | `unwrap()` in `main` no longer excused | RS-35 already refused it |
| BeautifulRust | Library code returns iterators; `impl Into` not for applications | already RS-28, RS-30 |
| BeautifulRust | A documented behavior is not a must-fix | `rust-review` |

## The lint table

`[workspace.lints]` holds what a machine can, from BeautifulRust's
`lints/lints.toml` and clippy's own list. No level is a warning: the `clippy`
lane runs with `-D warnings`.

| Lint | Why it is off |
|---|---|
| `format_push_string`, `format_collect` | They ask for `let _ = write!(..)`, which throws a `Result` away |
| `string_add` | Google allows a two-part `+` (C10) |
| `exhaustive_enums` | Nothing outside the workspace matches these enums |
| `print_stdout`, `print_stderr` | Both crates are command lines (RS-107) |
| `arithmetic_side_effects` | 30 hits, each an index, a counter or a date that cannot overflow |
| `undocumented_unsafe_blocks` and its kin | Unsafe is forbidden |
| `allow_attributes_without_reason`'s escape, `#[expect(.., reason)]` | §0 refuses it: RS-04, by hand |
| the `nursery` group | Not stable in what it reports; Google disagrees with two of them |
| `clippy.toml`'s `max-fn-params-bools = 0`, `allow-unwrap-in-tests` | Google allows a commented `bool` (C1); a pin never unwraps |

## The review skill

`rust-review/SKILL.md` adapts BeautifulRust's `rust-review` (MIT, above). Kept:
the scope step, the order of what to look for, citing a line and a rule for
each finding, respecting a documented choice. Changed: the rules cited are
`RS-nn`, the tools are the gate's, the severities are `checklist.md`'s.
Dropped: Bevy, `cargo test` as a step, findings on missing tests (§7), its
lint offer and its fix form of `expect`.

## Skills looked at and not added

| Skill | Why |
|---|---|
| BeautifulRust `rust-best-practices` | Merged above. Installed beside this one it would teach `expect("why")`, `#[expect]` and unit tests, which §0, §7 and §14 refuse |
| BeautifulRust `rust-port` | Nothing here is ported from another language |
| Google `migrate-to-rust` (`google/skills`, `8fd3617`, the one Rust skill in it) | The same; and it is built on `proptest` coverage, PGO benchmarks and a telemetry report |
| The rest of `google/skills` | Google Cloud, Ads, Firebase and others; no Rust |

> The tables from here to "Exceptions" were written for Rustal. Their reasons
> name its parts (`framework/`, semgrep, gate:9); the verdicts hold here.

## Google rules dropped, replaced or narrowed

| Google rule | What happened | Why |
|---|---|---|
| G-05 Prefer small crates [chrome] | Dropped | Chromium build rule; the workspace layout is fixed in `Cargo.toml` |
| G-06 Flat file layout [chrome] | Dropped | Chromium build rule; Cargo's layout applies |
| G-09 C++ namespace glob merge | Dropped | No C++ in Rustal; the rest of G-09 is RS-10 |
| G-13 exceptions for C++ names and [chrome] crates | Dropped | No C++, no Chromium; the rule itself is RS-14 |
| G-15 `chromium::import!` [chrome] | Dropped | Chromium only |
| G-17 `hex_literal_case`, `format_macro_matchers` | Dropped | Unstable rustfmt options; `rustfmt.toml` holds stable options only |
| G-11 `imports_granularity = Module` | Kept as a hand check (RS-12) | The option is unstable, so rustfmt cannot apply it here |
| G-18 `#[rustfmt::skip]` for alignment or generated code | Replaced (RS-23) | gate:9 refuses every `rustfmt::skip` (§0) |
| G-08 a leaf module may hold `mod test` | Dropped | No test modules (§7) |
| G-27 "developer-facing binaries may panic" | Dropped | `unwrap_used` and `expect_used` are denied in every target |
| G-27 "tests may use panics for assertions" | Narrowed (RS-114) | Pins return `Result<(), String>`, the codebase's form; a kept `assert!` follows G-90 |
| G-27 panic for bugs and broken invariants | Narrowed (RS-36) | Rustal takes the variant G-27 names, "report even broken invariants via `Result`": the framework panics only in a `const fn` that refuses a malformed declaration at compile time, and §14 bars a panic that input can reach |
| G-49 no `async` [chrome] | Dropped | Rustal is async on tokio |
| G-50 sequences over threads [chrome] | Dropped | Chromium only |
| G-51 `fuchsia_sync::Mutex` [Fuchsia] | Dropped | Fuchsia only |
| G-62 "fine to `allow` the lint"; enum variants may go undocumented | Replaced (RS-80) | `missing_docs = "deny"`, no suppressions (§0, §14); every public item and module is documented |
| G-63 consider examples | Narrowed (RS-86) | gate:3 compiles and runs doc examples, and §7 allows no test of a code path, so an example shows use only |
| G-65, G-70, G-71 unsafe code | Replaced by one line (RS-87) | `unsafe_code = "forbid"` (§14) |
| G-72 platform exceptions for unstable features | Dropped | Android, Chromium and Fuchsia only; the base rule is RS-88 |
| G-88 prefer `expect` over `unwrap` | Replaced (RS-35) | Both are denied (§14) |
| G-99 per-codebase test framework [chrome] [Fuchsia] | Replaced (RS-111 to RS-116) | §7: no unit or integration tests; contract pins are the only Rust tests. Google's naming (G-61) and assertion-message rules (G-90, G-91) carry over to pins |

**Clippy and Google.** The workspace enables no `nursery` group. So `derive_partial_eq_without_eq` and `missing_const_for_fn` (nursery)
are off, and the skill follows Google (RS-57, RS-92).
`wildcard_in_or_patterns` is different: it is in clippy's default `complexity`
group, so it is on. Its source returns early for any `#[non_exhaustive]`
enum, so Google's `Shape::Triangle | _ => {}` passes (RS-95). Source:
`clippy_lints/src/matches/wild_in_or_pats.rs` on rust-clippy `master`, read
2026-10-28.

## BeautifulRust additions taken

| Addition | Skill rule | Why |
|---|---|---|
| BR-2 data-carrying enums instead of "X only when Y" fields | RS-45 | Concrete, and a reviewer can point at the field |
| BR-5 no `#![deny(warnings)]` in source | RS-05 | Checkable by grep; lint levels already live in `[workspace.lints]` |
| BR-6 lints configured in `[workspace.lints]` | RS-05 | Matches the workspace config |
| BR-8 borrow-checker tactics before a clone | RS-25 | Adds steps to G-20 and keeps Google's allowance of a pragmatic clone |
| BR-10 take by value when storing, not `&T` plus a clone | RS-26 | Checkable at the signature |
| BR-11 no `&mut` out-parameters except buffers | RS-32 | Checkable at the signature |
| BR-15 acronyms as one word | RS-73 | Partly mechanical (`upper_case_acronyms`) |
| BR-18 domain verbs for resource constructors | RS-77 | Matches `Connection::open`; extends G-59 without conflict |
| BR-22 bare, additive feature names | RS-79 | Checkable in `Cargo.toml` |
| BR-23 an invariant newtype validates fallibly, no infallible `From` (the `#[repr(transparent)]` part left) | RS-43 | Checkable; `repr` matters only with unsafe or FFI, which are forbidden |
| BR-24 `Option` for absence, never sentinels | RS-37 | Checkable; agrees with G-27 |
| BR-25 `PathBuf` and `Duration` inside the code (the `NonZero*` part left) | RS-33 | Checkable at the type; the `NonZero` advice is judgment |
| BR-27 `Debug` on public types, hand-written to redact secrets, no `Clone` on secrets | RS-46, RS-47 | Limited to `framework/`, which G-30 already asks to anticipate needs; redaction follows §14 |
| BR-28 `Display` on error types | RS-38 | The codebase's errors all have it |
| BR-29 `From`/`TryFrom` not `Into`/`TryInto`; `TryFrom` over lossy `as` | RS-59, RS-110 | `from_over_into` enforces the first; casts are greppable |
| BR-31 `Deref` only on pointers and owning wrappers | RS-62 | Checkable per impl |
| BR-32 bounds on `impl`, not on the struct | RS-63 | Checkable; the framework already writes it this way |
| BR-33 hand-written `Ord` or `Hash` comes with agreeing siblings | RS-58 | Partly mechanical (two correctness lints) |
| BR-34 `new()` and `Default` agree (providing `new()` beside `Default` left) | RS-56 | Checkable; the extra `new()` would fight G-04 in application code |
| BR-37 narrowest visibility; private fields | RS-20 | Checkable; the framework uses `pub(crate)` and `pub(super)` throughout |
| BR-46 most general closure bound (parameter order rules left) | RS-64 | Checkable at the bound; the order rules are judgment |
| BR-48 error `Error` + `source()`, no `String`/`()`/`Box<dyn Error>` public error, lowercase `Display`, `From<Upstream>` (Send/Sync, `anyhow` and shape rules left) | RS-38, RS-39, RS-40 | Each part checkable; the framework has no `anyhow`, and its errors already meet Send and Sync |
| BR-51 destructors never fail, panic or block | RS-109 | Checkable per `impl Drop` |
| BR-52 `# Errors` sections; examples use `?`, never `unwrap()` (word-count summary, parameter prose and section order left) | RS-84, RS-86 | Checkable; the codebase writes `# Errors` already |
| BR-53 collect fallible steps into `Result<Vec<_>, E>` (combinator-versus-match left) | RS-100 | Concrete; the other half is G-92's judgment |
| BR-54 named drop guards (closure rebinding left) | RS-70 | A real bug class; partly mechanical |
| BR-55 named `const` for magic numbers; log through `tracing` | RS-106, RS-107 | Checkable; matches `MIN_SECRET_BYTES` and the semgrep print rule |
| BR-57 no lock across `.await`, no user closure under a lock (message passing and lock count left) | RS-66, RS-67 | Two clippy lints and one grep; the rest is design judgment |
| BR-58 `async fn` over `fn -> impl Future`; no blocking in async (library runtime rule left) | RS-68, RS-69 | One clippy lint and one grep; the framework owns the tokio runtime by design |
| BR-§10 document the end state, not its history | RS-85 | Checkable by grep for ticket chronology in doc comments; agrees with G-69's `//` TODO form |

## BeautifulRust additions left

| Addition | Why left |
|---|---|
| BR-1 Rust-shaped code, named smells | Not checkable as stated; its `Deref` part is BR-31 |
| BR-3 run fmt, clippy, test, doc before handback | Superseded by §0: the gate is `bin/gate.sh`, one cargo at a time |
| BR-4 `#[expect(.., reason)]` suppressions | Fights §0 gate:9, which refuses every `#[allow]` and `#[expect]` |
| BR-7 refactoring rules | Workflow, not style; its "pin behavior with tests first" fights §7 |
| BR-9 `impl AsRef` on read-only parameters | Adds generics G-24 weighs against in application code |
| BR-12 owned data in structs | Judgment; the framework's startup contexts borrow on purpose |
| BR-13 freeze with `let data = data;` | Preference with nothing worth checking |
| BR-14 no `Arc` or `Box` in public signatures | Fights the framework's design: `Context::service` returns `Arc<S>` |
| BR-16 bare `get`, `_unchecked` siblings | `_unchecked` belongs to unsafe, which is forbidden; the rest is G-73 |
| BR-17 conversion prefixes carry cost | Already G-55 through the API Guidelines' C-CONV |
| BR-19 iterator types named after their method | No case in the tree |
| BR-20 verb-object-error names | The codebase names errors after their system (`ConfigError`, `MigrateError`) |
| BR-21 no `Service`/`Manager` suffixes; no module name in the type | `Service` is a Rustal kind, and `data::DataError` is the codebase's form |
| BR-26 `bitflags` for independent flags | A new dependency; G-25 enums cover choices |
| BR-30 `FromIterator`, `Extend`, `IntoIterator` on collections | The framework defines no collection type yet; G-30 adds impls on need |
| BR-35 builder thresholds and shape | Judgment thresholds; `Registry::with_commands` already follows G-73's `with_` form |
| BR-36 group four or more constructor arguments | The generated `Registry::new` takes seven by design; clippy's `too_many_arguments` sets the line |
| BR-38 sealed traits | No case yet; the framework seals by private fields that only a generated registry fills |
| BR-39 hide iterator types | Covered by G-22's `impl Iterator` |
| BR-40 one public path; no foreign `pub use`; no leaked third-party types | Fights the framework's design: it re-exports `sea_orm` and `axum::http` types so a module needs no dependency of its own |
| BR-41 no `ErrorKind` internals | Judgment with no check |
| BR-42 essential methods inherent, traits forward | Judgment; G-31 allows both |
| BR-43 concrete before generic before `dyn`; no nested generics | G-33 covers generics against `dyn`; the rest is judgment |
| BR-44 object safety early; minimal required methods | Judgment; `Command::ARGS`'s default already shows the form |
| BR-45 method or free function by receiver | Judgment; `AppSecret::check` is a fair exception |
| BR-47 macro input looks like output | Rustal writes few macros; G-52 and G-53 rank them last |
| BR-49 `anyhow` or `eyre` in applications | Not a workspace dependency; a module returns `Failure` or its own typed error |
| BR-50 pair a panicking convenience with a fallible sibling | Rustal writes no panicking API (RS-36) |
| BR-56 `Send` pinned by a `const` assertion | The kind, service and repository traits already require `Send + Sync + 'static` |
| BR-59 unsafe policy | `unsafe_code = "forbid"` |
| BR-60 crate, dependency and semver rules | Fixed by the workspace config and gates 5, 6 and 11; nothing is published (D-5) |
| BR-61 test rules | Fight §7 |
| BR-62 performance order | Judgment; G-92's example already shows `with_capacity` |

## Conflicts between BeautifulRust and Google

In each, the skill follows Google, unless the constitution decides.

| Conflict | Outcome |
|---|---|
| C1 `bool` parameters: BR bans them in every public signature | Google: an enum only where the meaning is not obvious, with a call-site comment otherwise (RS-31) |
| C2 cloning for the borrow checker: BR never | Google: a clone is acceptable when borrows grow too complex (RS-25) |
| C3 `Eq` and `Ord`: BR derives them eagerly | Google: prefer `PartialEq` and `PartialOrd` (RS-57) |
| C4 eager trait impls in application code | Google: application code adds impls on need; `framework/` anticipates (RS-46) |
| C5 `Copy`: BR only for small types, never for errors | Google: `Copy` whenever it will stay so, errors included (RS-54) |
| C6 glob re-exports and `use super::*` | Google's three allowed globs (RS-10) |
| C7 `#[non_exhaustive]` exemptions | Google's exemptions: fixed sets, options structs built with `..Default::default()` (RS-94) |
| C8 `catch_unwind` at FFI boundaries | Google: never called (RS-104); Rustal has no FFI |
| C9 panics in developer-facing binaries | The constitution decides: `unwrap` and `expect` are denied everywhere (RS-35), stricter than both |
| C10 two-string `+` | Google: `format!` for more than two parts (RS-105); `string_add` is not enabled |
| C11 docs on every public item | The constitution decides: `missing_docs = "deny"` and no suppressions (RS-80), which agrees with BR here |
| T1 where unsafe lives | Moot: unsafe is forbidden |
| T2 `unwrap()` in `main` | The constitution decides: denied (RS-35) |
| T3 test location and framework | The constitution decides: contract pins under `tests/pins/` only (RS-111, RS-112) |

## Ignibyte's own

| Rule | Why |
|---|---|
| RS-117 proofs of laws | §7 gained the category on 2026-12-15 (TICKET-030); neither guide speaks of a model checker |

## Exceptions

Rustal's own exceptions to a rule, each the operator's choice over a rework
(2026-10-28, `docs/planning/plan.md`; TICKET-062's audit, proposal P7). The
checklist's patterns for these rules leave them out.

| Rule | Exception | Why |
|---|---|---|
| RS-72 (§20) | `crates/recipes/build.rs` writes `$OUT_DIR/recipes.rs`, which `crates/recipes/src/catalog.rs` `include!`s | It embeds `recipes/catalog.toml` and each recipe folder's `recipe.toml` and templates as `include_str!` data, so an installed `ignibyte` carries them (TICKET-003, from Rustal's `cli/build.rs`); it generates no logic and needs no dependency |
