# The adapter's protocol, version 1

`ignibyte-adapter --prefix <folder of the releases>` reads one request from its standard input and
prints one answer. It works on a project of the Rust engine with the programs of the exact
release the project is recorded with, as `crates/project/CONTRACT.md` has it, and with no other.
`fixtures/adapter-1` has a request and its answer for every operation and every word below; in
them a path begins with `/work`, and `<id>` and `<sha256>` stand for the real ones.

## The request

One JSON object in UTF-8, `ignibyte.request/1`, of at most 1 MiB. A field that is not named here,
one that is there twice, and one the operation does not take are refused. `null` is a field left
out. Every path is a whole one.

| Field | Is | Taken by |
|---|---|---|
| `schema` | `ignibyte.request/1` | all |
| `id` | the caller's own, 1 to 128 bytes, which the answer repeats | all |
| `operation` | one of the six | all |
| `engine` | `rust` | all; needed by all but `discover` |
| `project` | a folder of the project | all but `create` |
| `into`, `name`, `release` | the folder to make the app in, its name, and the release by its whole commit | `create`; `discover` takes `release`, and never beside `project` |
| `starter` | a checkout of the starter, in place of the download | `create` |
| `offline` | whether cargo and npm use no network | `create`, which then needs a `starter`; `build` |
| `arguments` | what the release's program is given, a list of words | `scaffold`, `workflow` |
| `preview` | whether nothing is to be written | `scaffold` |
| `help` | the words of a command, a list | `discover` |
| `prerequisites` | whether the tools that the engine needs are looked for | `discover` |

| Operation | Does | `result` |
|---|---|---|
| `discover` | tells what there is. It starts nothing but the release's own `--help`, when `help` asks for it, and each tool's `--version`, when `prerequisites` does | `operations`; with no project `releases`, which holds those `installed` and what is `unsound`; with one `programs`, `lock` and `hooks`; `help`; `prerequisites`, each tool with its `name`, the `path` of the first in `PATH`, the `version` it answered with in the project, or in `/` with none, and its `fault`: why it is not there or did not answer, a blank answer too |
| `create` | makes an app by `ignibyte new`, and records it with the release | `root`, `lock`, `hooks` |
| `scaffold` | runs `make:…`, `regenerate`, `remove:page`, `look own` or `surface`, the first word of `arguments` | `changed`, the project's files that differ; `lock`; and of a preview `writes`, the release's `ignibyte.writes/1` |
| `build` | holds what is generated to its specs, then `npm run build` and `cargo build --locked`, on this machine | `inputs`, one SHA-256 of the project's own files; `lock`; `binaries`, each with its `name`, `path` and `sha256` |
| `check` | runs the project's own gate, `ignibyte check`. It empties the database that the project's own `.env` names for its scenarios | `checks`, each with its `name` and whether it `passed` |
| `workflow` | runs `wf start`, `status`, `pass`, `note`, `reopen`, `abandon` or `wall` | `changed`, `lock` |

`lock` has a `state`: `recorded`, or the word by which `build` would refuse it. `hooks` says of each
client by what its hooks find their program: `record`, `path`, `mixed`, `none` when it has none, or
`unreadable`. Hooks written by an older release go by `path`. A file of hooks behind a link, its
folder's or its own, is `unreadable`: it may be another app's, so it is not opened.

## The answer

One JSON object, `ignibyte.response/1`. Every field is always there.

| Field | Is |
|---|---|
| `id`, `operation` | the request's, or `null` when they cannot be told |
| `ok` | whether it was done |
| `error` | `null`, or a `word` and what it `says`. The words never change; what is said may |
| `effect` | what may have been written, below |
| `started` | the programs the adapter started itself, in order: `name`, `path`, `arguments`, `exit` (`null` when a signal ended it), and what was `said`: its `bytes`, and the last 64 KiB as `tail`. `sha256` is there for a program of the release, which was held to it |
| `project` | `null`, or the project once it is proven: `root`, `id`, `engine`, `revision`, `document`, and the SHA-256 of its `file` |
| `result` | what was found or made. It may be there beside an error |
| `diagnostics` | at most 200 of the project's faults: `level`, `says`, and as far as they are known `file` (from the project's folder), `line`, `code`, `crate` (of a package that is not the project's, with no path) and `check` |

| `effect` | Means |
|---|---|
| `none` | nothing was written, and no program of a release and no build was started. A tool may have been asked its version |
| `read` | programs ran, and the project's own files were compared and are as they were |
| `written` | something was written, or may have been. A build and a check always say so once they have begun |

The project's own files are all of it but `.git`, `node_modules`, `public/build`, `storage` and
`target`, where tools and the app itself keep what is theirs. The bytes of `.env` are never read.

The exit is 0 when it was done, 2 when it was refused with the effect `none`, and 1 for the rest.
What the programs say goes to the error stream as it comes.

## The words

Those of `CONTRACT.md`: `ambiguous`, `busy`, `changed`, `engine-differs`, `exists`, `lock-differs`,
`lock-missing`, `malformed`, `no-project`, `packages-differ`, `provider-differs`,
`provider-missing`, `tool-differs`, `tool-missing`, `tool-unpinned`, `unknown-schema`,
`unreadable`, `unrecorded`, `unsafe-path` and `usage`. And the adapter's own:

| Word | Means |
|---|---|
| `unknown-operation` | none of the six |
| `compiler-missing` | no cargo or no rustc, or not the toolchain the project names. None is fetched |
| `node-missing` | no node or no npm |
| `generated-differs` | a generated file is not what its spec writes. `diagnostics` names each |
| `failed` | a program ran and did not end well, or its answer is not one |
| `unrecorded-after` | the app is made and kept, and its record was refused, for the reason that is said |

## What is held

- **Before anything is started, by `scaffold`, `build`, `check` and `workflow`:** the request, the
  record, the lock, the release's document and both of its programs; and that no link in the
  project leads out of it, its `target`, `storage`, `public/build` and `node_modules` included, for
  there tools write.
- **By `discover`:** the request, the record, the document and both programs. It tells how the lock
  is and refuses nothing for it, does not look through the project for links, and waits for no
  writer. Of the project it reads the record, the lock, the engine's marks and the two files of
  hooks, and none of them through a link.
- **By `create`:** the request, the document and both programs, that `into` is in no project and
  that the name is free; and that a `starter` that is given holds itself alone. The release copies
  what is behind a link, so one that leads out of the starter, or to a folder it is in, is
  `unsafe-path`, but in what is not copied: `.git`, `target`, `node_modules` and `.env`.
- **The environment.** A program is given `PATH` (its whole paths), `HOME`, `USER`, `LANG`,
  `LC_ALL`, `TMPDIR`, `CARGO_HOME`, `RUSTUP_HOME` and `PLAYWRIGHT_BROWSERS_PATH` of the caller's,
  and no other. Beside them it is told to build in the project's own `target/` and to fetch no
  toolchain; with `offline`, cargo and npm are told to use no network, and npm not to ask for a
  newer npm. A project's database is what its own `.env` says.
- **One writer.** An operation on a project, but `discover`, holds the `flock` on `.ignibyte` that the record's writers hold, and
  the programs it starts keep it until they end. Two that only read may stand side by side.
- **A build's program is told only when nothing changed.** The project's own files are compared
  before and after, by their bytes, their numbers and when they were last changed, so a file that
  was changed and put back counts. A package from a folder outside the project is refused.
- **Arguments** that name another folder or another program, `--root` and `--bin`, are refused, and
  so is a draft read from outside the project.
- `wf guard` and `wf after` are a client's, by `ignibyte-pair hook`. `wf read` counts only when its
  page reaches the agent byte for byte, which inside an answer it does not.

## What is not

What the project's own code does as it is built or run; cargo's and npm's settings and caches in
`HOME`; `node_modules`, which is not compared with its lock. A new app's toolchain is known only
once it is made: before that, the toolchain that answers in `into` is asked. A signal to the
adapter does not end the programs it started.
