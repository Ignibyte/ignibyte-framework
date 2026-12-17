---
name: rust-style
description: Rust style rules for Ignibyte Framework, from Google's Rust style guide and BeautifulRust, under the constitution. Load before writing, editing or reviewing any `.rs` file, a recipe generator or template that emits Rust, or a recipe's golden output, and before any code review of Rust.
---

# Rust style for Ignibyte

For the agent that builds Ignibyte's core and the one that builds an app with
it. Each rule is one checkable imperative. To review code, load `rust-review`
too: it says how, and this says against what.

**Precedence, strictly:**

1. `CONSTITUTION.md` and the workspace config (`Cargo.toml`, `clippy.toml`,
   `rustfmt.toml`, `bin/gate.sh`).
2. Google's Rust style guide.
3. BeautifulRust, only for the additions tagged `[BR-n]` below.

When this file and the gate disagree, the gate wins. Say so in your report.

**Tags.** `[G-nn]` is a Google rule, `[BR-n]` a BeautifulRust addition, `[§n]`
a constitution section, `[Cargo.toml]` the workspace config. A marker says a
tool already enforces the rule here, so you need not check it by hand: `(fmt)`
rustfmt, `(clippy: lint)`, `(rustc: lint)`, or `(ignibyte-gates: detector)`.
A rule with no marker is yours to check. `checklist.md` beside this file is
the audit form of the same rules.

**The trial and an app** are packages of their own, outside this workspace's
lint table. A `clippy` marker for a lint that is off by default does not hold
there: check by hand.

## Tools and the public rules

- **RS-01** Follow the Rust Style Guide and the Rust API Guidelines wherever
  this file is silent. [G-01]
- **RS-02** Treat every crate here, and an app, as application code: nothing is
  published. Google's API rules are strong recommendations there. They bind on
  what another crate calls, such as `ignibyte_recipes::written` from the gates.
  [G-02, G-03]
- **RS-03** In application code, write what the ticket needs: no generic
  parameter, trait or option for a caller that does not exist. [G-04]
- **RS-04** Add no suppression: no `#[allow]`, `#[expect]`, `#[ignore]`,
  `#[rustfmt::skip]` or `gitleaks:allow`. Fix the source.
  (clippy: allow_attributes, for `#[allow]`; the rest by hand) [§0, §15]
- **RS-05** Set lint levels only in `[workspace.lints]`, inherited by
  `[lints] workspace = true`; never `#![deny(..)]` in source. [BR-5, BR-6]
- **RS-06** Add a dependency to `[workspace.dependencies]` and name it with
  `{ workspace = true }`; write no crate-level version or edition. [Cargo.toml]
- **RS-07** Run one cargo command at a time, never kill one, and run
  `bin/gate.sh` last. [§0]

## Code organization

- **RS-08** Name a leaf module after its primary item: `Failure` lives in
  `failure.rs`. [G-07]
- **RS-09** Put only `mod` declarations, re-exports and a little code that ties
  them together in a non-leaf module (`lib.rs`, `mod.rs`). A type and its impls
  go in a leaf. [G-08]
- **RS-10** Use no glob import. Allowed: `use super::*` in an inline module,
  `use Enum::*` inside a function that is mostly a match on that enum, and
  `pub use submodule::*` in a non-leaf module. [G-09]
- **RS-11** Define no prelude module. [G-10]
- **RS-12** Import from one module per `use` statement: no `::` inside the
  braces. rustfmt cannot do this here, because `imports_granularity` is
  unstable and `rustfmt.toml` holds stable options only. [G-11]
  ```rust
  use crate::entity::{self, Spec};         // good
  use std::path::{Path, PathBuf};          // good
  use std::{fs, path::Path};               // bad: two modules in one statement
  ```
- **RS-13** Import a trait inside the function that uses it, unless the whole
  file uses it. [G-12]
- **RS-14** Call another module's free function through its module name:
  `mem::take(name)`, `entity::specs(root)`, not a bare `take(name)`.
  [G-13]
- **RS-15** Import types and traits and use them unqualified. Qualify a name
  that would be ambiguous (`io::Error`, `fmt::Result`) or rename it
  (`use std::io::Error as IoError`). [G-14]
- **RS-16** Never edit a file marked `// @generated`. Change its source and run
  `ignibyte regenerate`. Build a capability with its `ignibyte make:*` command and
  edit only its seams; fix a generator, never its output. [§20]
- **RS-17** Write no HTML in Rust. A page is a template in
  `resources/views/`, made by its recipe, and so is a mail.
  (ignibyte-gates: markup) [§14]
- **RS-18** Answer a request with the framework's own types (`Redirect`,
  `laravel::Result`) and a page with `page(…)` and its struct. Build no response
  by hand, and call no `view`. (ignibyte-gates: views, for `view`) [§14]
- **RS-19** Read and write only the module's own tables, through its models,
  and write no raw SQL. (ignibyte-gates: data) [§14]
- **RS-20** Give an item the narrowest visibility that works: private, then
  `pub(super)`, `pub(crate)`, `pub`. Keep fields private unless the struct is
  plain data. [BR-37]

## Formatting

- **RS-21** Let `cargo fmt --all` decide layout: 100 columns, edition 2024
  style, field-init and `?` shorthand. (fmt) [G-16, G-17]
- **RS-22** Write an invisible character in a literal as an escape:
  `"\u{200D}"`. (clippy: invisible_characters) [G-17]
- **RS-23** Never skip formatting, not for alignment and not for generated
  code: a generator emits code that rustfmt leaves unchanged.
  (the recipe pins, for generated code) [§0, replaces G-18]

## Ownership and borrowing

- **RS-24** Prefer unique ownership and borrows to `Rc` and `Arc`. Use `Arc`
  when the alternative is unreasonably complex, as for a value that request
  handlers and tasks share. [G-19]
- **RS-25** Clone to get a real copy, not to quiet the borrow checker. First
  try a block that ends the borrow, a named `let`, or `mem::take`,
  `mem::replace` or `Option::take`. When the borrows become too tangled, a
  clone is acceptable. Cloning an `Arc` is not a deep copy. [G-20, BR-8]
- **RS-26** Take a parameter by value when the function stores or consumes it;
  never take `&T` and clone it inside. [BR-10]

## Function inputs and outputs

- **RS-27** Take `&str`, `&[T]`, `&T` and `Option<&T>`, not `&String`,
  `&Vec<T>`, `&Box<T>` and `&Option<T>`. (clippy: ptr_arg, borrowed_box;
  `&Option<T>` by hand) [G-21]
- **RS-28** From an API another crate calls, return `impl Iterator` (or a named iterator)
  when callers only iterate. Return `Vec<T>` when callers need it owned, when
  the code builds one anyway, or in application code where it is simpler.
  [G-22]
- **RS-29** In an API another crate calls, take `impl IntoIterator<Item = T>`
  when the function only iterates. Application code may take `&[T]`. [G-23]
- **RS-30** Use an `impl Into<T>` parameter only in a published API where
  call-site ease matters; application code almost never. [G-24]
- **RS-31** Use an enum, not a `bool`, for a parameter whose meaning is not
  obvious at the call site. For a `bool` you keep, name it in a comment at the
  call. [G-25, G-26]
  ```rust
  entity::make(&root, &arguments, true)            // bad: true what?
  entity::make(&root, &arguments, Mode::DryRun)    // good
  regenerate(&root, /* allow_drop */ true, mode)   // acceptable
  ```
- **RS-32** Return several values as a tuple or a struct, never through `&mut`
  out-parameters. A caller-owned buffer is the exception. [BR-11]
- **RS-33** Use the precise std type inside the code: `PathBuf` and `&Path` for
  paths, `Duration` for spans. Convert the config's `*_seconds` integer at the
  edge. [BR-25]

## Reporting errors

- **RS-34** Return `Option` when the cause is obvious (absent, no match), and a
  typed `Result` when the caller needs to know why. [G-27]
- **RS-35** Never call `unwrap()` or `expect()`, in shipped code or in a pin.
  Return the error, or match on the value. (clippy: unwrap_used, expect_used)
  [§14, replaces G-88]
- **RS-36** Report a broken invariant as an error too. Write no `panic!`,
  `unreachable!`, `todo!`, `unimplemented!` or `assert!`, and slice and index
  with `.get()`. Never wrap a fallible value in
  `unwrap_or_else(|| panic!(..))` to get past RS-35.
  (clippy: panic, unreachable, todo, unimplemented, indexing_slicing,
  string_slice; `assert!` by hand) [G-27, §14, §15]
  ```rust
  let after = text.get(at + 1..).unwrap_or_default(); // good
  let after = &text[at + 1..];                        // bad
  ```
- **RS-37** Use `Option` for absence, never a sentinel such as `-1`, `0` or
  `""`. [BR-24]
- **RS-38** Give every error type `Display` and `std::error::Error`, and return
  a wrapped cause from `source()`. Never use `String`, `()` or
  `Box<dyn Error>` as a public error type. [BR-28, BR-48]
- **RS-39** Write an error's `Display` in lower case with no closing full
  stop. Name the path, key or value at fault, and never a secret or a URL with
  its password: `"cannot read {path}: {source}"`. [BR-48, §14]
- **RS-40** Implement `From<Upstream>` for an error so `?` converts it
  (`impl From<io::Error> for ConfigError`). Use `map_err` to add context or for a
  one-off. [BR-48]
- **RS-41** End the process by returning `ExitCode` from `main`, never with
  `std::process::exit`. (clippy: disallowed_methods) [clippy.toml]

## Types

- **RS-42** Use a newtype, not a type alias, when the type has its own meaning
  or API, may change representation, or is easy to mix up with another value
  of the same base type. [G-28]
- **RS-43** A newtype that holds an invariant checks it once, in a fallible
  constructor (`try_new`, `TryFrom`, `FromStr`), and has no infallible `From`
  of the raw value. [BR-23]
- **RS-44** Prefer named fields to tuples and multi-field tuple structs. A
  one-field newtype or a very local tuple is fine. [G-29]
- **RS-45** Use an enum with data instead of a field that means something only
  when another field is set. [BR-2]

## Traits

- **RS-46** Derive `Debug` on every type another crate can name, plus the
  traits a caller will plausibly need. In an app, add an impl when code needs
  it. (rustc: missing_debug_implementations) [G-30, BR-27]
- **RS-47** Hand-write `Debug` for a type that holds a secret so that it prints
  no part of it (`SignIn`'s password), and do not implement `Clone` on it.
  [BR-27, §14]
- **RS-48** Implement the std trait when a method does its job: `impl FromStr`,
  not an inherent `from_str`. Keeping both is fine.
  (clippy: should_implement_trait, for its fixed list) [G-31]
- **RS-49** Derive what a `#[derive]` can produce; write no such impl by hand.
  (clippy: derivable_impls, for `Default`) [G-32]
- **RS-50** Prefer generic parameters (`P: Page`, `impl Trait`) to
  `dyn Trait`, unless code size matters. [G-33]
- **RS-51** Define a trait only for generic code, for `impl Trait` or
  `dyn Trait`, or as an extension trait. Never use a trait only to group
  methods. [G-34, G-35]
- **RS-52** Name an extension trait `…Ext`, and define it in the crate that
  owns the extended type.
  [G-36, G-37, G-58]
- **RS-53** Give a type with public fields every trait that all its fields
  implement. [G-38]
- **RS-54** Implement `Copy` when the type will clearly stay `Copy`, error
  types included when their fields allow. [G-39, G-40]
- **RS-55** Implement `Clone` on most types, but not on a type that stands for
  an external resource or a secret. [G-41]
- **RS-56** Implement `Default` for a type with `new()` or an obvious default
  state; when both exist, one calls the other. (clippy: new_without_default)
  [G-42, BR-34]
- **RS-57** Prefer `PartialEq` to `Eq` and `PartialOrd` to `Ord`, unless the
  type needs reflexivity or a total order. For a likely map key, implement
  `Hash` and `Eq`, and `Ord` when the order is clear. The workspace enables no
  nursery lints, so `derive_partial_eq_without_eq` stays off. [G-43, G-44, G-45]
- **RS-58** When you hand-write `Ord`, `PartialEq` or `Hash`, hand-write the
  related impls so they agree. (clippy: derived_hash_with_manual_eq,
  derive_ord_xor_partial_ord) [BR-33]
- **RS-59** Implement `From` and `TryFrom`, never `Into` or `TryInto`.
  (clippy: from_over_into) [BR-29]
- **RS-60** Pair an important `From` impl with an inherent constructor (`new`,
  `from_foo`). [G-46]
- **RS-61** Implement `Default` on an options struct whose fields are all
  public, so callers write `..Default::default()`. [G-47]
- **RS-62** Implement `Deref` only on a smart pointer or an owning wrapper,
  never to borrow another type's methods. [BR-31]
- **RS-63** Put trait bounds on the `impl` block, not on the struct:
  `struct Provider<U>` with `impl<U: Authenticatable> Provider<U>`. [BR-32]
- **RS-64** Bound a closure parameter by the most general trait that works:
  `FnOnce`, then `FnMut`, then `Fn`. [BR-46]

## Concurrency

- **RS-65** Never use the contents of a poisoned mutex
  (`PoisonError::into_inner`, `get_ref`, `get_mut`); treat poisoning as a
  failure. [G-48]
- **RS-66** Never hold a `std::sync::Mutex` guard or a `RefCell` borrow across
  `.await`. (clippy: await_holding_lock, await_holding_refcell_ref) [BR-57]
- **RS-67** Never call a caller's closure while you hold a lock. [BR-57]
- **RS-68** Never block inside `async`: no `std::fs`, `std::thread::sleep` or
  long CPU loop. Use tokio's I/O or `spawn_blocking`. [BR-58]
- **RS-69** Write `async fn`, not `fn -> impl Future`, outside trait
  definitions. (clippy: manual_async_fn) [BR-58]
- **RS-70** Bind a guard you keep to a name (`let _guard = ..`); `let _ = ..`
  drops it at once. (rustc: let_underscore_lock, for locks) [BR-54]

## Macros

- **RS-71** Express an API as functions, types and traits first, then
  `macro_rules!`, then code generation, and a proc macro last. Before adding a
  macro, weigh what IDEs, search and refactors lose. [G-52, G-53]
- **RS-72** Generate code only through `ignibyte make:*` and
  `ignibyte regenerate`; add no other generator or `build.rs` codegen. [§20]
  One exception: `crates/recipes/build.rs` writes `$OUT_DIR/recipes.rs`,
  which `crates/recipes/src/catalog.rs` `include!`s: a type alias, the text
  of `recipes/catalog.toml`, and one `const` table of `include_str!`s, each
  recipe folder's `recipe.toml` and templates, and nothing else. It embeds
  them as data, so an installed `ignibyte` carries every recipe; it
  generates no logic and needs no dependency. (`SOURCE.md`, "Exceptions")

## Naming

- **RS-73** Follow std naming, with an acronym as one word (`HttpClient`,
  `Uuid`). (rustc: non_camel_case_types, non_snake_case,
  non_upper_case_globals; clippy: upper_case_acronyms, for an all-capital
  name) [G-54, BR-15]
- **RS-74** Prefix a conversion by cost and ownership: `as_` borrows cheaply,
  `to_` costs work, `into_` consumes `self` (`String::into_bytes`).
  (clippy: wrong_self_convention) [G-55]
- **RS-75** Name a lifetime on a type for what it borrows (`'store`, `'req`).
  A single letter is fine for `'_`, for very generic types, and for a method's
  input-to-output link, two at most. [G-56]
- **RS-76** Name a generic parameter after its main bound (`P: Page`,
  `M: Marker`, `S: Service<M>`); use `T` or `U` only for "any type". [G-57]
- **RS-77** Name constructors `new`, `new_with_foo` for a second one, and
  `try_new` for one that returns `Result`; name a conversion `from_foo` with
  its `From` impl; give a resource a domain verb (`Connection::open`).
  [G-59, G-60, BR-18]
- **RS-78** Do not abbreviate: drop no letters from a word, and use no
  initialism an outsider would not know (`mgr`, `cnt`, `usr`). Common ones
  stay (`id`, `url`, `http`). [G-61]
- **RS-79** Name a Cargo feature for what it adds (`serde`), never `use-serde`
  or `no-std`. A feature only adds. [BR-22]

## Documentation

- **RS-80** Document every public item with `///`, enum variants included, and
  every module with `//!` at the top of its file, private modules included.
  (rustc: missing_docs, denied; it does not see private modules)
  [§14, replaces G-62's exceptions]
- **RS-81** Make each doc say what the signature cannot: the contract, what it
  refuses, its side effects, what it never logs. Never restate the name, and
  never explain the language. [G-62, G-67]
  ```rust
  /// Removes an element.                                    // bad
  /// The version one second after the one `stem` starts with, carried into
  /// the minute, hour, day, month and year.                // good
  ```
- **RS-82** Write docs in Markdown, in sentences with capitals and full stops,
  and link items as ``[`Type`]``. [G-66, G-68]
- **RS-83** Use `///` for the item that follows, `//!` for the module, and `//`
  for notes to the maintainer. Both on one item is good: the doc for the
  caller, the `//` for whoever edits it. Write docs in the source, not through
  a macro. [G-68, G-69]
- **RS-84** Add `# Errors` to every public function that returns `Result`,
  naming each error case. (clippy: missing_errors_doc, for an exported one)
  Describe a lifetime parameter only when it carries a contract the signature
  does not show, under `# Lifetimes`. [BR-52, G-62]
- **RS-85** Document the end state, not its history. Write no "came with
  TICKET-010" in a doc. A pending change is a `//` note that names its ticket.
  [BR-§10, G-69]
  ```rust
  /// The kinds of part a recipe makes.
  // TICKET-030 adds the event and its listener.
  const KINDS: [&str; 5] = [..];
  ```
- **RS-86** Write a doc example only to show use, never to test behavior:
  the `pins` lane compiles and runs it, and §7 allows no test of a code path.
  Use `?` with a hidden `# fn main() -> Result<(), E>`, never `unwrap()`, and never
  mark the block `ignore`. [G-63, BR-52, §7]

## Other Rust features

- **RS-87** Write no `unsafe`. The workspace forbids it, so there is no
  `SAFETY:` comment or `# Safety` section to write. (rustc: unsafe_code)
  [§14, replaces G-65, G-70, G-71]
- **RS-88** Use no unstable feature; the pinned toolchain is stable. (rustc)
  [G-72]
- **RS-89** Name accessors `foo()` (a borrow, or a `Copy` value), `foo_mut()`,
  `set_foo(value)`, `take_foo()`, `replace_foo(value)` and
  `with_foo(|foo| ..)`, never `get_foo()`. Give a value behind a `Mutex` or
  `RefCell` a `with_foo` accessor, never a returned guard. [G-73, G-74]
- **RS-90** Implement `is_empty()` with `len()`.
  (clippy: len_without_is_empty) [G-75]
- **RS-91** Use no `#[doc(hidden)]` item of a crate you do not own. [G-76]
- **RS-92** Make a public function `const` only if it will stay `const`; the
  nursery lint `missing_const_for_fn` is off. [G-77]
- **RS-93** Overload an operator only for its mathematical or logical meaning.
  [G-78]
- **RS-94** Mark `#[non_exhaustive]` a public enum, or a public struct with
  public fields, that other crates match or build and that will grow. Leave a
  fixed set (`Visible`, `Hidden`) and an options struct built with
  `..Default::default()` exhaustive. [G-79, G-80]
- **RS-95** Match a `#[non_exhaustive]` enum by listing its variants, with the
  ones you ignore in the last arm. Clippy's `wildcard_in_or_patterns` skips
  `#[non_exhaustive]` enums, so Google's form passes. When you need only one or
  two variants, use `if let` or `let .. else`. [G-89]
  ```rust
  match shape {
      Shape::Circle => draw_circle(),
      Shape::Square => draw_square(),
      Shape::Triangle | _ => {} // good: names the known variant it ignores
  }
  ```
- **RS-96** Mark a function `#[must_use]` when ignoring its result is a mistake
  (a getter, a builder step, a pure function), and a type when every function
  returning it is such (an error, a lazy value). Do not repeat it on a
  function whose type already has it.
  (clippy: must_use_candidate, double_must_use) [G-81, G-82]
- **RS-97** Run no code before `main`: no `ctor`, no static with side effects.
  [G-83]

## Implementation concerns

- **RS-98** Write enough types that a reader can follow. Annotate the result of
  `.into()`, `.parse()`, `.collect()` and long chains. Prefer
  `let routes: Vec<Route> = ..` to a turbofish; `_` is fine inside a turbofish
  the compiler forces. [G-84, G-85, G-86]
- **RS-99** Use `if let` or `let .. else` instead of a check followed by a
  separate extraction. (clippy: unnecessary_unwrap, for the unwrap shape)
  [G-87]
  ```rust
  let Some(committed) = committed else { // good: the pattern proves it is Some
      return Err(format!("{FILE} is missing; `ignibyte surface` writes it"));
  };
  if committed.is_none() {               // bad: a check, then a second look
      return Err(format!("{FILE} is missing"));
  }
  let committed = committed.unwrap_or_default();
  ```
- **RS-100** Collect fallible steps into `Result<Vec<_>, E>` and apply `?`;
  do not count failures by hand. [BR-53]
- **RS-101** Use a `for` loop when a chain would hold conditionals or change
  state outside itself; keep chains short. [G-92]
- **RS-102** Bind a chain to a named variable, then loop over the variable;
  never put a chain in a `for` header. Write `for`, not `.for_each(..)`.
  [G-93, G-94]
- **RS-103** Use a combinator when it names the logic (`any`, `position`,
  `find`), instead of a loop that sets a flag. [G-95]
- **RS-104** Never call `panic::catch_unwind`, not as a last defense either.
  [G-96]
- **RS-105** Build a string of more than two parts with `format!` or `write!`
  and inline arguments (`"{name}: {cause}"`), never a `+` chain, and never
  `str::replace` on a template. [G-97, G-98]
- **RS-106** Give a magic number a named `const` whose doc says where the value
  comes from (`SAFE_INTEGER`). [BR-55]
- **RS-107** In an app, log through `tracing` and never print; a console
  command answers through the framework's output. `ignibyte` and
  `ignibyte-gates` print only where the command line is run (`cli.rs`,
  `check.rs`, `main.rs`). Leave no `dbg!`. (clippy: dbg_macro) [BR-55]
- **RS-108** Read the process environment only in an app's configuration, and
  never change it, a pin included. [§14]
- **RS-109** Never let a destructor fail, panic or block. Give fallible
  teardown its own `close(self) -> Result<(), E>`. [BR-51]
- **RS-110** Convert a number with `From` where nothing can be lost and
  `TryFrom` where it can, never `as`. (clippy: as_conversions) [BR-29]

## Tests: contract pins, and proofs of laws

- **RS-111** Write no unit test and no integration test: no
  `#[cfg(test)] mod tests`, no `#[test]` of a code path. A behavior claim is
  proven by a live run in the notes, and a page by its screenshot baseline.
  [§7, replaces G-99]
- **RS-112** Write a Rust test only as a contract pin: a recipe's golden, a
  detector's planted violation, or a document or config held to the gate. Put
  it in `<crate>/tests/pins/<contract>.rs` and list it in
  `tests/pins/main.rs`. [§7]
- **RS-117** Prove a law, where pure code has one, in a `proofs` module under
  the code it proves, behind `#[cfg(kani)]`: one `#[kani::proof]` a law, named
  as a sentence, over every input (`kani::any`) and never an example. Say in
  its doc what it assumes. Give it a planted break, `planted/<proof>.patch` in
  its crate. An `assert!` there is the claim, so RS-36 and RS-114 do not apply
  to it. (`bin/proofs.sh`) [§7]
- **RS-113** Name a pin as a sentence of what holds
  (`the_committed_surface_is_fresh`), spelled out with no abbreviation.
  [G-61, §7]
- **RS-114** Return `Result<(), String>` from a pin. Fail with an `Err` that
  names what was expected, what was found, and the command that fixes it. An
  `assert!` you keep says why the condition should hold, never the condition
  again. (clippy: panic_in_result_fn, missing_assert_message) [G-90, G-91]
- **RS-115** In a detector's pin, plant the violation and check that it is
  named red, as well as that the clean tree passes. [§0]
- **RS-116** Keep a variable from a child process with `command.env_remove`,
  never by changing the pin's own environment. [§7]

## In an app

- Every rule above applies, and `ignibyte check` is the gate that holds the
  app: its lanes decide where they differ from a marker here.
- An app is application code (RS-02, RS-03): prefer concrete types, `Vec<T>`
  returns and `&[T]` parameters.
- Build every capability with its `ignibyte make:*` command, edit only its
  seams, and never edit a generated file (RS-16).
- Reach the framework through its public paths, and use none of its
  `#[doc(hidden)]` items (RS-91).
