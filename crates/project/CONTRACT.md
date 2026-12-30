# The project contract, version 1

A project says which engine made it, by which exact release, and on which lock. This is enough
to write a reader from, in any language. `fixtures/contract-1` holds a reader to it.

## Two documents

Both are JSON objects in UTF-8. A field that is not named here is refused, and so is a field
that is there twice, at any depth. An object is never given as a list of its values, nor a word as an object. `null` is an optional field left out. A list with names is in
order of name, by bytes, with no name twice.

- A **name** has 1 to 64 letters, digits, `-` and `_`, all ASCII, a letter or a digit first.
- A **version** has 1 to 64 letters, digits, `.`, `-`, `+` and `_`, all ASCII.
- A **commit** has 40 lower-case hex digits, a **SHA-256** 64.
- A **path** is inside a folder: 1 to 512 bytes, parts joined by `/`, none empty, `.` or `..`,
  with no `\` and no control character.

### `ignibyte.provider/1`: one release of an engine

Its owner makes it once from the release's bytes, and it never changes. At most 1 MiB.

| Field | Is |
|---|---|
| `schema` | `ignibyte.provider/1` |
| `engine`, `name` | names: the engine's, and the provider's |
| `revision` | the commit it was built from |
| `tools` | at least one: `name`, `version`, `revision` (its commit) and `builds`, each a `target` (a name, as `linux-x86_64`) and a `sha256`, in order of target. It may be empty: then no claim is made |
| `lock` | below |
| `marks` | at least one set. A set is a list of at least one mark: a `path`, and either `first_line` or `schema`, of 1 to 512 bytes and no control character |

| `lock` has | Is |
|---|---|
| `at` | `project`, when each project has its own, or `provider`, when the release has one for all |
| `path` | where it is, in the project or in the provider's folder |
| `format` | `cargo`, for cargo's lock, or `pins`, for a JSON object of names and commits |
| `sha256` | of its bytes: there when `at` is `provider`, and only then |
| `family` | which packages are the engine's: names, and beginnings that end in `*` |
| `source` | cargo's `source` of them, 1 to 512 bytes with no control character: there when `format` is `cargo`, and only then |
| `packages` | at least one, each of the family: `name`, `version` (cargo's alone) and `digest`, cargo's checksum or the commit |

### `ignibyte.project/1`: one project

It is `.ignibyte/project.json`, at most 64 KiB, and goes with the project's history.

| Field | Is |
|---|---|
| `schema` | `ignibyte.project/1` |
| `id` | a random UUID (version 4, lower case), drawn once |
| `engine` | the engine's name |
| `provider` | `name`, `revision`, and the `sha256` of the release's document |
| `tools` | the `name` and `version` of each of the release's |
| `lock` | `at` and `path` as the release has them, and the `sha256` of the lock's bytes |

A move, a rename, a clone and a changed lock keep the `id`. A copy is the same project.
The file names no program to run and no place of one: what runs is the caller's choice alone.

## Finding a project

A folder **shows** a project when it has any of these: an entry `project.json` in `.ignibyte/`,
whatever it is; another entry there, but for what a killed writer left (Writing, below); a
`.ignibyte` that is not a folder; or a mark that is looked for. Those of `catalog.json` always are, whichever
releases were given, and those of each release given beside them. A mark is there when its file is a normal one, of
at most 16 MiB, whose first line, up to the first line feed, or whose JSON object's `schema` is
the one named. An engine's marks are **whole** when one of its sets is, and a **part** when some mark is
there and no set is whole.

An entry of `.ignibyte/` other than `project.json` is **unexplained** unless the project's engine has a mark with
a path in that folder: then what is there may be its own.

The project is the nearest folder that shows one, from the resolved starting folder up. It is
judged as it is. A folder above is never used in its place.

**With no file**, in this order: what is unsafe is refused; a folder above that shows a project
makes it `ambiguous`; and it is `ambiguous` unless one engine's marks are whole, no other's are
there, and nothing is unexplained. What is left
is `unrecorded`, and its engine is named.

The catalog has the marks of an engine whose owner put them there, so one release alone is enough
to read or record a project, and a tree of two engines is refused with either one's. An engine that is
neither in the catalog nor given is seen by its metadata alone, as unexplained. Its marks elsewhere are
not seen: the answer names the engines that were looked for. A catalog that changes is a new version of the cases.

## Reading

Each step refuses before the next is looked at.

1. The call: `usage`. Each document given: `provider-missing`, `unknown-schema`, `malformed`.
2. Two engines asked for: `engine-differs`. Two documents of one release that differ:
   `provider-differs`.
3. The project is found: `no-project`, `unrecorded`, `ambiguous`, `unsafe-path`.
4. Its file: `unsafe-path`, then `unknown-schema` before any other field is judged, then the rest
   of its form, `malformed`, but for a lock's path that is none, `unsafe-path`.
5. Another engine asked for than its own: `engine-differs`.
6. A mark that is a link, or no normal file: `unsafe-path`. Any mark of another engine, or
   an unexplained entry: `ambiguous`.
7. Its release, by engine, name and revision: `provider-missing`. **No other is used in its
   place.** The document's hash, the tools and the lock's place, and a release's lock's hash, are as the file has them:
   `provider-differs`.
8. Its lock. `project`: the file in the project. `provider`: the file in the provider's folder, when
   the caller names it, and else it is `not-given`. That folder named for a project's lock is `usage`. `lock-missing`; `malformed`; the engine's packages, `packages-differ`; its
   bytes, `lock-differs`.
9. Each program given, in the order of the release's: `tool-missing`, `tool-unpinned`,
   `tool-differs`. One the release has not, or given twice, is `usage`.

**The engine's packages** are those of the family. Each of the release's is there once, from its
source, with its version and digest, and no other of the family is. A project's own packages are
none of them, and change the lock's bytes alone.

No link is followed inside a project, in any part of a path. A program or a document that is itself a link is refused too.
Nothing is written and nothing is run.

### The answer

`ignibyte.reading/1`, a JSON object: `root` (the project's whole path), `file` (the SHA-256 of
its file), `id`, `engine`, `provider`, `revision`, `document` (the SHA-256 of the release's),
`tools` (`name`, `version`, `revision`, `evidence`), `pair`, `lock` (`at`, `path`, `sha256`, `evidence`) and
`known` (the engines whose marks were looked for, in order of name).

`evidence` is `verified` when the bytes were hashed now and are the release's; `not-given` when the
release says what they are and none were given; `unpinned` when it does not say. `pair` is
`verified` when every tool is, and else `unverified`.

## Writing

- **Recording** comes after the engine's own creation, and never before it. It asks for a folder
  with no entry `project.json` (`exists`), that shows no project above it (`ambiguous`), and is of the chosen
  engine by its marks, by the rules above. Whole marks of another engine alone are `engine-differs`. An empty folder is recorded
  too: a creation may leave one. Any other is `no-project`. The lock is read as above; for a release's lock with no
  folder given, its document's hash is taken.
- **Taking a changed lock** names the SHA-256 of the project's file that was reviewed. Another is
  `changed`. All else must be as reading wants it, the engine's packages and each program given too, before anything is written. The lock's hash is
  replaced, and no other byte of the file.
- A document is written with two spaces for each depth, its fields in the order above, and one line
  feed at the end. Reading it and writing it again gives the same bytes. That is not leave to write over one.
  One that would be over the limit a reader has, 64 KiB or 1 MiB, is `unsafe-path` before anything is touched.
- A writer holds an exclusive `flock` on the folder `.ignibyte`, without waiting (`busy`), from its
  first look to its end. It looks, and only then removes what killed writers left. It writes the whole file as `.pending-project.<SHA-256 of its bytes>.json` there, to
  the disk, looks again, and moves it into place in one step that, for a new file, fails when one is there
  (`renameat2` with `RENAME_NOREPLACE`). So the file has one name at every moment, and a writer killed after that step leaves
  nothing beside. A file system that cannot do it is `unreadable`: the pending file goes, and `.ignibyte`
  too when this writer made it.
- **What a killed writer left** is a normal file under such a name, with the bytes the name tells or with none. The next writer
  that writes removes it, a refused one leaves it, and it is no part of a project. Anything else under such a name is an entry like another: it is
  never removed and never written over.
- A document of a release is written to a new file. A file that is there, or one with its name and `.pending`, is `exists`.

## Refusals

A refusal is exit 2, and `<program>: <word>: <what to do>` on standard error. The words do not
change. Every entry of the project keeps its path, type, mode, owner, size, bytes, link target and time of
change. The time a file was last read is not counted. One refusal may touch the folder `.ignibyte` alone: `busy`,
`exists` or `changed` that comes of another writer in the same moment. And `unreadable` may
come of a disk that fails: while the file is written, which moves the time of a folder, or once it is in place. Read the project again.

| Word | Means |
|---|---|
| `ambiguous` | marks of two engines, a part of one's, metadata nothing explains, or a project inside another |
| `busy` | another writer holds the metadata folder |
| `changed` | the project is not what was reviewed, or changed meanwhile |
| `engine-differs` | the engine asked for is not the project's |
| `exists` | the file to be written is there |
| `lock-differs` | the lock has other bytes, with the same packages of the engine's |
| `lock-missing` | no lock where it belongs |
| `malformed` | a document or a lock that cannot be read as one |
| `no-project` | nothing here is a project |
| `packages-differ` | a package of the engine's is missing, extra, there twice, or another |
| `provider-differs` | the release's document disagrees with the project's file, or with another of the same release |
| `provider-missing` | the release, or its document, is not there |
| `tool-differs` | the program has other bytes than the release's |
| `tool-missing` | the program is not there |
| `tool-unpinned` | the release has no build of it for this target |
| `unknown-schema` | a kind or a version this reader does not know |
| `unreadable` | the system would not read or write something |
| `unrecorded` | a project of one engine, with no file yet |
| `unsafe-path` | a link, no normal file, too large, or a path that leaves the folder |
| `usage` | the call itself is wrong |

## What it does not say

- That a program did what it should: a hash says which one it is.
- That a locked package is used: a lock may hold one that no build takes.
- Whose hands are safe. It guards against mistakes, not against the user who owns the files.
- That two engines agree. Each owner's reader has to pass the same cases first.

## The cases

`fixtures/contract-1/cases.json`. It never changes: a new version of the contract is a new folder.
In an empty folder put `documents/` from beside it; then the case's `tree`, each path and its text; then
take away `take`, write `put`, and make each `folder`, `link` (its target), `pipe`, and `closed` file
(mode 000). Hold an exclusive `flock` on the folder `hold`. Run `call` in that folder. A `word` is the refusal. An
`answer` has the fields that are told, with `root` from that folder on. `wrote` is what the file then holds, with `<id>` for a new id;
without it, nothing changed. A reader that does not write runs those whose `call` begins with `read`.
