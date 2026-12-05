# rust-style audit checklist

The audit form of `SKILL.md`, for a reviewer or for a spike that audits code
already written. One row per rule a person must judge, and per rule a search
can check that rustfmt, clippy, rustc, semgrep and gate:9 do not. Rules those
tools fully enforce have no row: RS-04, RS-18, RS-21 to RS-23, RS-35, RS-41,
RS-58, RS-59, RS-66, RS-69, RS-87, RS-88, RS-90, RS-116.

**How to run it.**

- Run each pattern from the repository root with ripgrep. Each one names its
  path (`.` or `framework/src`), so ripgrep never waits on stdin; narrow the
  path to scope a run. `-t rust` limits a search to `.rs` files. Alternatives
  are separate `-e` flags, so no pattern holds a pipe.
- A positive `-g` glob beats ripgrep's ignore files, and with `--files` it
  beats `-t rust` too, so a pattern that names one ends it in `*.rs` and
  leaves out `**/node_modules/**`.
- Five patterns (RS-10, RS-14, RS-72, RS-82, RS-94) use `-P`, so ripgrep must
  be built with PCRE2: `rg --pcre2-version` says whether it is. A `-U`
  pattern that matches the line above reports the line after `\K`.
- The two exceptions in `SKILL.md`, RS-10's entity prelude and RS-72's
  `cli/build.rs`, are left out of their patterns.
- Skip the planted cases under `gates/` (`gates/semgrep/`,
  `gates/suppressions/`) and `cli/tests/pins/fixtures/`: they break rules on
  purpose.
- A pattern finds candidates, never verdicts. Read each hit against the rule
  in `SKILL.md`.
- A finding in a file marked `// @generated` is a finding against its
  generator (RS-16). Fix the generator, then run `rustal regenerate`.
- Record each finding as `file:line`, the rule id, its severity and the
  smallest fix.

**Severity.** `must`: a defect, fixed in the audit's follow-up ticket.
`should`: fixed when the code is next touched, or argued as an exception in
the notes.

**Scope paths.** In the framework repository, library code is `framework/src`,
and application code is `modules/`, `site/`, `cli/` and `gates/`. In a site,
every crate is application code.

| Rule | Look for | Pattern | Severity |
|---|---|---|---|
| RS-03 | A generic parameter, trait or option in application code with one caller | `rg -n -e 'fn \w+<' -e '^\s*pub trait ' -g 'modules/**' -g 'site/**' .` | should |
| RS-05 | Lint levels set in source, or a crate that does not inherit the workspace lints | `rg -n -e '#!\[deny' -e '#!\[warn' -e '#!\[forbid' -t rust .`; `rg -n -A1 '^\[lints' -g '**/Cargo.toml' .` | should |
| RS-06 | A crate-level version, edition or dependency version, in a crate or in a template that writes one | `rg -n -e '^version = "' -e '^edition = "' -e '= "[0-9]' -g '*/**/Cargo.toml' -g 'cli/recipes/*/templates/*Cargo.toml.tmpl' -g '!**/golden/**' .` (the golden pin holds the goldens to the templates) | must |
| RS-08 | A leaf file whose name does not match its primary item | `rg -n -e '^pub struct ' -e '^pub enum ' -e '^pub trait ' -t rust -g '!**/mod.rs' -g '!**/lib.rs' -g '!**/golden/**' .` (RS-09 judges `mod.rs` and `lib.rs`) | should |
| RS-09 | A type, trait or impl defined in `lib.rs` or `mod.rs` beyond tie-together code | `rg -n -e '^pub struct ' -e '^pub enum ' -e '^pub trait ' -e '^impl' -g '**/mod.rs' -g '**/lib.rs' .` | should |
| RS-10 | A glob import outside the three allowed cases and the entity exception | `rg -n -P '(?<!sea_orm::entity::prelude)::\*;' -t rust .` | must |
| RS-11 | A prelude module | `rg -n 'mod prelude' -t rust .` | should |
| RS-12 | A `use` that reaches into two modules inside its braces | `rg -U -n '^\s*(pub(\([a-z]+\))? )?use [^;]*\{[^};]*::' -t rust .` | should |
| RS-13 | A trait imported at file scope and used in one function; an import the edition 2024 prelude already gives | `rg -n '^use .*Trait\b' -t rust .`, then count its uses in the file; `rg -n -e '^\s*use std::future::(Into)?Future\b' -e '^\s*use std::convert::Try[FI]' -e '^\s*use std::iter::FromIterator\b' -t rust .` | should |
| RS-14 | A free function imported by name and called bare, alone or inside braces | `rg -n -P -e '^use [a-z_]+(::[a-z_]+)+;' -e '^\s*use [^;]*\{[^}]*\b(?!self\b)[a-z][a-z_]*\b[^}]*\};' -t rust .` (read whether each lower-case name is a function, a module or a macro) | must |
| RS-15 | A type written with its module path in code, not in a `use` | `rg -n '::[a-z_]+::[A-Z]\w+' -t rust .` (skip `use` lines and ambiguous names); `rg -n ':\s*&?(mut )?std::[a-z_]+::[A-Z]' -t rust .` (a parameter, closure parameter or binding) | should |
| RS-16 | A capability file not made by its `rustal make:*` command, or an edited generated file | `rg -l '@generated' -t rust -g '!**/golden/**' .`, then `git log -p` on each hit; compare kind folders with the recipe outputs (the golden pin holds the goldens, the drift pin the rest) | must |
| RS-17 | HTML in a Rust string | `rg -n -e '</[a-z]' -e '<[a-z]+ [a-z-]+="' -t rust .` | must |
| RS-19 | A module reaching another module's tables, or the raw connection outside a repository | `rg -n -e 'DatabaseConnection' -e 'execute_unprepared' -e 'Statement::from' -g 'modules/**' .` | must |
| RS-20 | An item wider than its callers need; a public field on a type that keeps an invariant | `rg -n '^\s*pub [a-z_]+: ' framework/src modules` (where a field can carry an invariant); `rg -n '^pub fn' -g 'modules/**' .` | should |
| RS-24 | `Rc` or `Arc` where unique ownership or a borrow would do | `rg -n -e 'Rc<' -e 'Arc<' -t rust .` | should |
| RS-25 | A clone that only quiets the borrow checker | `rg -n -e '\.clone()' -e '\.to_owned()' -t rust .` | should |
| RS-26 | A `&T` parameter cloned into the value the function builds | `rg -n 'fn \w+\([^)]*: &str[^)]*\)\s*->\s*Self' -t rust .` | should |
| RS-27 | `&Option<T>` in a parameter (clippy does not catch it here) | `rg -n '&Option<' -t rust .` | must |
| RS-28 | A framework function returning `Vec<T>` that callers only iterate | `rg -n -- '-> Vec<' framework/src` | should |
| RS-29 | A framework function taking `&[T]` that only iterates | `rg -n 'fn \w+[^{]*: &\[' framework/src` | should |
| RS-30 | `impl Into<T>` in application code | `rg -n 'impl Into<' -t rust -g '!framework/**' .` | should |
| RS-31 | A `bool` parameter whose meaning the call site does not show | `rg -n 'fn \w+\([^)]*: bool' -t rust .` | should |
| RS-32 | An `&mut` out-parameter that is not a caller-owned buffer | `rg -n 'fn \w+\([^)]*[a-z_]+: &mut [A-Z]' -t rust .` | should |
| RS-33 | A path held as a string, or a span held as an integer, past the config edge | `rg -n -e '_seconds: u' -e '_ms: u' -e 'path: String' -e 'path: &str' -t rust .` | should |
| RS-34 | `Result<T, ()>`, or `Option` where the caller needs the cause | `rg -n -e 'Result<[^>]*, \(\)>' -e '-> Option<' -t rust .` | must |
| RS-36 | A panic on a path input can reach; indexing with an outside index; a panic that dodges RS-35. A panic in a `const` item or a `const fn` evaluated at build time is allowed: it is a build error | `rg -n -e 'panic!' -e 'unreachable!' -e 'todo!' -e 'unimplemented!' -e 'assert' -e 'or_else\(.{0,8}panic' -t rust -g '!**/tests/**' .`; `rg -n '[a-z_)]\[[a-z_]+\]' -t rust .` | must |
| RS-37 | A sentinel value for absence | `rg -n -e '== -1' -e 'return -1' -e 'Ok\(-1\)' -e '"" =>' -e '== ""' -t rust .` | should |
| RS-38 | An error type without `Display` and `Error`, a cause not returned by `source()`, or `String`, `()` or `Box<dyn Error>` as a public error | `rg -n -e 'pub enum \w*Error' -e 'pub struct \w*Error' -e 'Box<dyn [^>]*Error' -t rust .`; `rg -n 'pub .*fn .*Result<.*, String>' -t rust -g '!**/tests/**' .` | should |
| RS-39 | An error message with a capital or a closing full stop | `rg -n -e 'write!\(f, "[A-Z]' -e 'write!\(f, "[^"]*\."' -t rust .` | should |
| RS-39 | An error message or log line that can carry a secret or a URL with its password; a foreign error's `Display` that quotes its input | `rg -n -i -e '!\([^)]*\{[a-z_.]*secret' -e '!\([^)]*\{[a-z_.]*password' -e '!\([^)]*\{[a-z_.]*url' -e '!\([^)]*\{[a-z_.]*token' -t rust .`; then read each foreign error a `Display` or `source()` passes on | must |
| RS-40 | The same `map_err` written at many call sites instead of one `From` | `rg -n 'map_err' -t rust .` | should |
| RS-42 | A type alias that should be a newtype | `rg -n '^\s*(pub )?type \w+ =' -t rust .` | must |
| RS-43 | A validating newtype with an infallible `From` of its raw type | `rg -n 'impl From<[a-z&]' -t rust .` | should |
| RS-44 | A multi-field tuple struct, or a tuple read as `.0` and `.1` far from where it was built | `rg -n -e 'struct \w+\([^)]*,' -e '\)\.1\b' -t rust .` | should |
| RS-45 | A field that means something only when another field is set | `rg -n -B2 -A2 ': Option<' -t rust .` (look for a sibling `bool` or kind field) | should |
| RS-46 | A public framework type without `Debug` | `rg -n -B3 -e '^pub struct' -e '^pub enum' framework/src` | should |
| RS-47 | A secret-holding type with a derived `Debug` or any `Clone` | `rg -n -i -B3 -e 'struct \w*secret' -e 'struct \w*token' -e 'struct \w*password' -t rust .` | must |
| RS-48 | An inherent method that does a std trait's job | `rg -n -e 'fn from_str' -e 'fn to_string' -e 'fn default\(' -e 'fn from_iter' -t rust .` (outside a trait impl) | should |
| RS-49 | A hand-written impl a `#[derive]` would produce | `rg -n -e 'impl Clone for' -e 'impl PartialEq for' -e 'impl Hash for' -e 'impl Debug for' -e 'impl fmt::Debug for' -t rust .` | should |
| RS-50 | `dyn Trait` in a framework parameter where a generic would do | `rg -n 'dyn ' framework/src` | should |
| RS-51 | A trait with one implementer and no generic use | `rg -n '^\s*(pub(\(crate\))? )?trait ' -t rust .` | must |
| RS-52 | An extension trait not named `…Ext`, or defined away from the type it extends | `rg -n '^\s*(pub(\(crate\))? )?trait ' -t rust .` (look for a trait implemented only on foreign types) | should |
| RS-53 | A public-field type missing a trait every field has | see RS-20's first pattern | should |
| RS-54 | A small value type, or an error with `Copy` fields, that is not `Copy` | `rg -n 'derive\(' -t rust .` | should |
| RS-55 | `Clone` on a type that stands for a resource or a secret; a plain type with no `Clone` | `rg -n -A1 'derive\([^)]*Clone' -t rust .` | should |
| RS-56 | A `Default` and a `new()` that do not agree, neither calling the other | `rg -n -A4 'impl Default for' -t rust .` | should |
| RS-57 | `Eq` or `Ord` derived with no need for reflexivity, a total order or a map key | `rg -n -e 'derive\([^)]*\bEq\b' -e 'derive\([^)]*\bOrd\b' -t rust .` | should |
| RS-60 | An important `From` with no inherent constructor beside it | `rg -n 'impl From<' -t rust .` | should |
| RS-61 | An options struct with all-public fields and no `Default` | see RS-20's first pattern | should |
| RS-62 | `Deref` on a type that is not a pointer or an owning wrapper | `rg -n 'impl.*Deref.* for' -t rust .` | should |
| RS-63 | A trait bound on a struct or enum definition | `rg -n -e 'struct \w+<[^>]*:' -e 'enum \w+<[^>]*:' -t rust .` | should |
| RS-64 | An `Fn` bound where `FnOnce` or `FnMut` would do | `rg -n -e 'impl Fn\(' -e ': Fn\(' -e 'dyn Fn\(' -t rust .` | should |
| RS-65 | The contents of a poisoned lock used | `rg -n -e 'PoisonError' -e 'into_inner' -t rust .` | must |
| RS-67 | A caller's closure run while a lock is held | `rg -n -A6 -e '\.lock()' -e '\.write()' -e '\.read()' -t rust .` | must |
| RS-68 | Blocking I/O, a sleep or a long CPU loop inside `async`; follow each sync helper an `async fn` calls | `rg -n -e 'std::fs' -e 'std::thread::sleep' -e 'File::open' framework/src site/src modules` (the CLI and the pins are synchronous) | must |
| RS-70 | A guard or a value with a meaning bound to `_`. A discarded `fmt::Result` of a write to a `String` is fine: it cannot fail | `rg -n 'let _ = ' -t rust .` | must |
| RS-71 | A macro where a function, type or trait would do | `rg -n -e 'macro_rules!' -e 'proc_macro' -t rust .` | should |
| RS-72 | Code generated outside `rustal make:*` and `rustal regenerate`, beyond the `cli/build.rs` exception | `git ls-files '*build.rs' ':!cli/build.rs'`; `rg -n -P 'include!(?!\(concat!\(env!\("OUT_DIR"\), "/recipes\.rs"\)\))' -t rust .` | must |
| RS-73 | An acronym written in capitals inside a longer name | `rg -n '\b[A-Z]{3,}[a-z]' -t rust .` | should |
| RS-74 | An `as_` method that allocates, or a `to_` that is free | `rg -n -e 'fn as_\w+' -e 'fn to_\w+' -t rust .` | should |
| RS-75 | A single-letter lifetime on a type | `rg -n -e "struct \w+<'[a-z][,>]" -e "enum \w+<'[a-z][,>]" -e "impl<'[a-z][,>]" -t rust .` | should |
| RS-76 | `T` for a parameter with a specific bound | `rg -n -e '<T: [A-Z]' -e ', T: [A-Z]' -t rust .` | should |
| RS-77 | A constructor returning `Result` not named `try_new`; a constructor named outside the conventions | `rg -U -n 'fn new(<[^>]*>)?\([^)]*\)\s*->\s*Result' -t rust .` (with `-U`, a signature broken over lines up to `-> Result` matches); `rg -n -e 'fn create\(' -e 'fn make\(' -t rust .` | should |
| RS-78 | An abbreviation an outsider would not know, or a word with letters dropped | `rg -n -w -e 'mgr' -e 'cnt' -e 'usr' -e 'svc' -e 'repo' -e 'resp' -e 'evt' -t rust .` | should |
| RS-79 | A feature named `use-*` or `no-*`, or one that removes an item | `rg -n -A10 '^\[features\]' -g '**/Cargo.toml' .` | should |
| RS-80 | A file with no `//!` module doc (missing_docs does not see private modules) | `rg --files-without-match '^//!' -t rust .` | must |
| RS-81 | A doc that restates the name or explains the language | `rg -n -e '/// Returns the ' -e '/// Gets ' -e '/// Sets ' -e '/// Creates a new ' -e '/// Removes ' -e '/// The [a-z]+( [a-z]+)?\.$' -t rust .` | should |
| RS-82 | A doc that is not a sentence, or a type named without a link | `rg -n -U -P -e '^[ \t]*[^/ \t\n][^\n]*\n\K[ \t]*///[ \t]+[a-z]' -e '^[ \t]*//[^/!\n][^\n]*\n\K[ \t]*///[ \t]+[a-z]' -e '^[ \t]*(///[ \t]*)?\n\K[ \t]*///[ \t]+[a-z]' -t rust -g '!**/golden/**' .` (a paragraph's first line; a crate's name may open it in lower case) | should |
| RS-83 | A maintainer note written as `///`, or docs produced by a macro | `rg -n -e '/// TODO' -e '/// FIXME' -e '/// NOTE' -t rust .` | should |
| RS-84 | A public function returning `Result` with no `# Errors` section | `rg -n -B14 'pub (async )?fn [^{]*-> Result' -t rust .` | should |
| RS-85 | History in a doc comment | `rg -n -e '//[/!].*TICKET-[0-9]' -e '//[/!].*came with' -t rust .` | should |
| RS-86 | A doc example marked `ignore`, using `unwrap()`, or asserting behavior | `rg -n -A15 '/// \x60{3}' -t rust .` | must |
| RS-89 | A `get_` getter, or a guard returned from a method | `rg -n -e 'fn get_\w+' -e '-> MutexGuard' -e 'Guard<' -e '-> Ref<' -e '-> RefMut<' -t rust .` | should |
| RS-91 | A `#[doc(hidden)]` item of another crate in use | `rg -n '::__' -t rust .` | must |
| RS-92 | A public `const fn` that may not stay `const` | `rg -n 'pub const fn' -t rust .` | must |
| RS-93 | An operator overloaded for something that is not arithmetic or logic | `rg -n -e 'impl Add\b' -e 'impl Sub\b' -e 'impl Mul\b' -e 'impl Div\b' -e 'impl Not\b' -e 'impl Shl\b' -e 'impl BitOr\b' -e 'impl Index\b' -t rust .` | should |
| RS-94 | A public enum or public-field struct that other crates match or build, likely to grow, without `#[non_exhaustive]` | `rg -n -U -P '(?<!#\[non_exhaustive\])\n\s*\Kpub enum \w+' framework/src` (an enum whose line above is not the mark); for a struct, RS-20's first pattern | must (enum), should (struct) |
| RS-95 | A bare `_ =>` over a `#[non_exhaustive]` enum where the variants could be listed | `rg -n '^\s*_ =>' -t rust .` | should |
| RS-96 | A getter, builder step or pure function without `#[must_use]` | `rg -n -B1 'pub (const )?fn \w+\(&self\) -> ' framework/src` | should |
| RS-97 | Code that runs before `main` | `rg -n -e '#\[ctor' -e 'ctor::' -e 'link_section' -t rust .` | must |
| RS-98 | An inferred type a reader cannot follow; a turbofish where a typed `let` would do | `rg -n -e '\.parse()' -e '\.into\(\);' -e '\.collect()' -e '::<' -t rust .` | should |
| RS-99 | A check followed by a separate extraction | `rg -n -e 'is_some()' -e 'is_none()' -e 'is_ok()' -e 'is_err()' -t rust .` | should |
| RS-100 | Failures of a loop counted or collected by hand | `rg -n -e 'errors.push' -e '\+= 1' -e 'error_count' -t rust .` | should |
| RS-101 | A long chain, or one holding conditionals or outside mutation | `rg -U -n '(\n\s*\.[a-z_]+\([^\n]*){6,}' -t rust .` | should |
| RS-102 | A chain in a `for` header, or `.for_each(..)` | `rg -U -n -e 'for \w+ in [^{]*\n\s*\.' -e '\.for_each\(' -e 'for .+ in [^{]*\.[a-z_]+\([^{]*\)[^{]*\{' -t rust .` | must |
| RS-103 | A hand loop with a flag where `any`, `find` or `position` names it | `rg -n -A2 '= true;' -t rust .` (look for `break`) | should |
| RS-104 | A call to `catch_unwind` | `rg -n 'catch_unwind' -t rust .` | must |
| RS-105 | A `+` chain of strings, or `str::replace` on a template | `rg -n -e ' \+ &' -e '\.replace\("[{%$]' -t rust .` | should |
| RS-106 | An unnamed number with a meaning | `rg -n '\b[0-9]{2,}\b' -t rust -g '!**/tests/**' .` | should |
| RS-107 | Printing outside the site's console (semgrep covers `framework/src` only); any `dbg!` | `rg -n -e 'println!' -e 'eprintln!' -e 'dbg!' -t rust -g '!framework/**' -g '!site/src/**' -g '!**/tests/**' .` | should |
| RS-108 | A module reading the process environment (semgrep covers `framework/src` only) | `rg -n -e 'env::var' -e 'vars_os' -e 'env!\(' -g 'modules/**' .` | must |
| RS-109 | A destructor that can fail, panic or block | `rg -n -A12 'impl Drop for' -t rust .` | must |
| RS-110 | An `as` cast that can lose data | `rg -n -e ' as u[0-9s]' -e ' as i[0-9s]' -e ' as f[36]' -t rust .` | should |
| RS-111 | A unit or integration test | `rg -n -e '#\[cfg\(test\)\]' -e 'mod tests' -t rust .`; `rg -n '#\[test\]' -t rust -g '!**/tests/pins/**' .` | must |
| RS-112 | A pin outside `tests/pins/`, or a pin that tests a code path rather than a golden, a detector or a document | `rg --files -g '**/tests/**/*.rs' -g '!**/tests/pins/**' -g '!**/node_modules/**' .`; `rg -n -A3 '#\[test\]' -g '**/tests/pins/**/*.rs' .` | must |
| RS-113 | A pin name that is not a sentence, or starts with `test_` | `rg -n -A1 '#\[test\]' -t rust .` | should |
| RS-114 | A pin failure that does not name expected, found and the fix; an assertion message that restates its condition | `rg -n -e 'assert' -e 'Err\(' -g '**/tests/pins/**/*.rs' .` | should |
| RS-115 | A detector without a planted violation shown red | `rg -n -i 'planted' -g '**/tests/**/*.rs' -g '!**/node_modules/**' .`; list each detector in `gates/` and `.semgrep.yml` | must |
