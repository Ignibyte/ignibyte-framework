# One `ignibyte` for every engine

`ignibyte-platform` is installed under the name `ignibyte`. A new project is made by the engine you
name. In a project that is there, it uses the engine and the exact release the project is recorded
with (`crates/project/CONTRACT.md`), from any folder of it, whatever `PATH` holds. When that release
is not here or is not whole it refuses. It never uses another in its place.

It is installed nowhere by default, and it replaces no `ignibyte` that is there. In a folder with no
record it refuses every word but its own, so do not put it before the `ignibyte` that an unrecorded
app needs.

## Installing

```bash
ignibyte-platform install --home ~/ignibyte --provider release.json \
    --tool ignibyte=… --tool ignibyte-gates=…
eval "$(~/ignibyte/bin/ignibyte env)"
```

`--home` has no default. `--link <folder>` puts a link to the command there, and only when it is asked
for. A second release is installed by the command that stands there, with no `--home`. Everything that
was given, and every place it would go, is looked at before anything is written. What is not from
here is left, and the installation is refused. The same installation again changes nothing.

A release's document is made from the lock of the trial it was released with, not from a new app's:
`ignibyte-project provider --lock trial/Cargo.lock …`.

`env` prints `IGNIBYTE_PAIR`, `IGNIBYTE_RELEASES` and the command's folder first in `PATH`, quoted for
a shell. Start a client in that shell, and the hooks of a recorded app ask its own release.

| In the folder | Is |
|---|---|
| `bin/ignibyte` | this program |
| `platform.json` | its SHA-256, the browser, the release that makes each engine's new projects, and the releases of other engines, by their bytes. At most 1 MiB |
| `releases/` | the Rust engine's releases, as `ignibyte-pair` keeps them |
| `engines/<engine>/<commit>/` | another engine's: `provider.json`, `adapter` when there is one, and `files/`, which has the release's lock when it has one for all its projects |

## The words

| Word | Does |
|---|---|
| `new <folder> --engine <engine>` | makes and records a project. The engine is always said. `--release` takes another release than the chosen one; `--offline` needs a `--starter` for Rust |
| `build`, `check`, `scaffold <recipe> …`, `flow start\|status\|pass …` | the same words for every engine, each one request to the project's engine. `--engine` says which you mean, and another is refused. `--json` prints the answer as it came |
| `doctor` | says of the command, each release, the project, its lock, its hooks and its engine's tools whether each is sound, and what to do. Outside a project, `--engine` says whose tools to look for |
| `configure` | says what is chosen. `--browser agent\|manual\|system` keeps where an agent shows its work, `agent` until one is chosen; nothing is opened. `--engine <engine> --release <commit>` chooses what makes new projects. The first release that can make one is chosen as it is installed. A project keeps its own in any case |
| `relock --was <sha256>` | records the project's lock as it is now, once the change is reviewed. `doctor` prints the line |
| `env`, `install` | above |
| any other word | is the project's release's, as `make:entity` or `wf`: the command becomes that program, in the project's folder, and its output and exit are its own. For the Rust engine alone |

The exit is 0 when it was done, 2 when it was refused with nothing written, and 1 for the rest. A
refusal has one word on the error stream: those of `CONTRACT.md` and `crates/adapter/PROTOCOL.md`, and

| Word | Means |
|---|---|
| `adapter-missing` | a release is known and has no program that works on its projects, or it may not be started |
| `adapter-differs` | that program has other bytes than were installed |
| `browser-missing` | there is no program here that opens the system's browser |

## Another engine

```bash
ignibyte install --provider clay.json --lock clay.lock.json --adapter clay-adapter
```

It needs its document (`ignibyte.provider/1`), its lock when its projects share one, and an adapter: a
program that is started as `adapter --prefix <its files/>`, reads one `ignibyte.request/1` and prints one
`ignibyte.response/1`, as `crates/adapter/PROTOCOL.md` has them, for its own engine and its own programs.
It is given `PATH` and the variables the protocol names, and nothing else. The protocol does not know its
programs, so it has to hold them itself.

Without an adapter its projects are recognized, and nothing is started for them. With one, an answer
that was done must tell the project whole, as its record has it, and a new project is read again from
its own record before it is said to be made.

The Rust engine's adapter is this program itself. No request, record or argument names a program to run.

## The examples

`fixtures/platform-1` has what each word says, on two fictional engines whose programs are scripts. They
show who is asked and what is refused, and nothing of a real engine at work.
