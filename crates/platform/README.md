# One `ignibyte` for every engine

`ignibyte-platform` is installed under the name `ignibyte`. A new project is made by the application
flavor you name, once its release was seen to work on this machine. In a project that is there, it uses the engine and the exact release the project is recorded
with (`crates/project/CONTRACT.md`), from any folder of it, whatever `PATH` holds. When that release
is not here or is not whole it refuses. It never uses another in its place.

It is installed nowhere by default, and it replaces no `ignibyte` that is there. In a folder with no
record it refuses every word but its own, so do not put it before the `ignibyte` that an unrecorded
app needs.

## Application flavors

An application flavor is what a project is built on: its recipes, its build and its checks. It is the
engine by the word a person chooses it with, `--flavor`; `--engine` is another spelling of the same
option, and records still say `engine`. `ignibyte flavors [--json]` lists what can be chosen here and
now. Choosing one installs nothing: a release, a tool, a browser or a database image that is missing is
named, and is for you to install.

That a release is installed, or chosen, is not enough to make a project with it:

```bash
ignibyte qualify ~/try-it --flavor rust --starter <checkout of the starter> [--offline]
```

It makes a real project in that new folder, with a page under a name drawn for this run, and sees it
through all six operations: the record and the lock, the page in the surface, the built program that
answers with it, all sixteen checks by name, one of which opens it in a browser, and a run begun and
abandoned. Nothing of it is taken from an answer alone. Then `qualified/rust/<commit>.json` says what
was seen, by which command, on which machine, with which native tools, compiler, browsers and cargo
settings, and has a seal over all of it. All of that is held again each time a project is made. When
one thing is another by then, such as an updated tool, the flavor is not offered until `qualify` ran
again, and the refusal names the difference. A run that fails or is cut short changes no qualification
that is there, and leaves none.

**It is good for local development on this machine, and for nothing else.** It says nothing of support
or of another machine. The record is a file of yours. Its seal finds an edit or a copy, and is no
signature: who owns the folder can write another seal too. What the machine can look up is then still
held. What it cannot, such as the words of what was seen, is believed. A record whose compiler files
were changed so is found out only when a project is there: `new` then fails, and leaves the project.

**What the trial project is kept apart from, and what not.** `check` empties a database, so `qualify`
makes one that nobody else has: PostgreSQL in a container of its own, by this machine's docker
(`/var/run/docker.sock`, whatever your docker settings name), from the image `postgres:18` that is here
already, with no network, its data in memory and its socket in the new folder. It takes no URL and no
container from you. The built app first connects to both databases by a word that only reads, and has to
be seen there; then the container, the socket, the databases, their sessions and their emptiness are
looked at (`preflight.json`), and only then is `check` asked. The container is removed by its id at the
end. After a kill it may stay: "What a cut run leaves", below. The password is in files of yours alone, and
`.env` is in no commit of the project. All else runs as you do, as any build does: cargo, npm, the app
and the browser can read and write what you can, fill your caches, and use the network. `--offline` tells cargo and npm
to ask none as the project is made and built, and keeps nothing else from it: `check` takes no such
option, and the browser that it opens looks for a way out by itself. To run it with no network, run it
where there is none. `qualify` is no sandbox for a release you do not trust. The folder stays; delete
it when you have looked at it.

**What a cut run leaves.** A run that was killed, or that lost docker's answer, can leave its one
container, stopped or running. Nothing looks for it or removes it later. `intent.json` in the run's
folder was there before docker was asked to make it: `label`, `image` and `folder` tell which one it
is, and hold no secret. `fixture.json` has its whole id too, once docker had told it. Find it:

```sh
docker --host unix:///var/run/docker.sock ps --all --quiet --no-trunc --filter label=<label>
```

Nothing said: none was made, or it is gone. Else look at each id that was said, which is 64 digits long:

```sh
docker --host unix:///var/run/docker.sock inspect --format '{{json .}}' <id>
```

It is the run's when all of this is so: `Id` is that whole id, and the one in `fixture.json` when that
file is there; `Image` is `image`; `Config.Labels` has `label`; and `Mounts` has one entry, of `Type`
`bind`, whose `Source` is `folder`. Exactly one is so: remove that one, by its whole id.

```sh
docker --host unix:///var/run/docker.sock rm --force --volumes <id>
```

When none is so, or more than one, remove none: it is someone else's, or the records are. Never remove
by a name, by a part of an id or by the label alone.

Only the Rust engine can be qualified so far. Another engine's adapter cannot say so of itself.

## When nobody knows whether it was done

Each request that may write, `new`, `build`, `check`, `scaffold`, `flow`, and a word that is handed to
the release, gets a line in `operations/` before anything is started. When its answer is lost, is none
that there can be, or a program of it was ended by a signal, the exit is 1, and nothing more that
writes is started in that project until the request is settled:

```bash
ignibyte reconcile                      # what is open
ignibyte reconcile <id>                 # what can be seen of it; nothing is started
ignibyte reconcile <id> --as done|not-done --because "<how you know>"
```

It settles by itself only what never started. Files that are as they were do not show that nothing was
done: a check or a build may have written to a database or elsewhere. `--id <text>` gives a request an
id of yours. The same request by the same id is not done again: what came of it is told. For anything
else the id is taken. `--asked-by <name>` is kept beside it, and nothing is chosen by it.

Not held: a release's program, `ignibyte-adapter` or `ignibyte-pair` started by its path, another
installation, an editor, and a client's hooks. Nothing prunes `operations/`, and what a program printed
may be in it.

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
| `platform.json` | its SHA-256, the browser, the release that is chosen for each engine's new projects, and the releases of other engines, by their bytes. At most 1 MiB |
| `qualified/<engine>/<commit>.json` | what was seen of a release here, `ignibyte.qualification/1` |
| `operations/` | each request that may write, and what came of it. Yours alone to read |
| `releases/` | the Rust engine's releases, as `ignibyte-pair` keeps them |
| `engines/<engine>/<commit>/` | another engine's: `provider.json`, `adapter` when there is one, and `files/`, which has the release's lock when it has one for all its projects |

## The words

| Word | Does |
|---|---|
| `flavors`, `qualify`, `reconcile` | above |
| `new <folder> --flavor <flavor>` | makes and records a project. The flavor is always said, and its release qualified here. `--release` takes another release than the chosen one; `--offline` tells cargo and npm to ask no network, and no other program; it needs a `--starter` for Rust |
| `build`, `check`, `scaffold <recipe> …`, `flow start\|status\|pass …` | the same words for every engine, each one request to the project's engine. `--flavor` says which you mean, and another is refused. `--json` prints the answer as it came, but for one that may not be taken for so: where it says that it was done and nobody knows that, what is kept of the request is printed, which has no `ok`, and the exit is 1 |
| `doctor` | says of the command, each release, the project, its lock, its hooks and its engine's tools whether each is sound, and what to do. Outside a project, `--flavor` says whose tools to look for |
| `configure` | says what is chosen. `--browser agent\|manual\|system` keeps where an agent shows its work, `agent` until one is chosen; nothing is opened. `--flavor <flavor> --release <commit>` chooses what makes new projects, once it is qualified. The first release that is installed is chosen, and makes none until it is qualified. A project keeps its own in any case |
| `relock --was <sha256>` | records the project's lock as it is now, once the change is reviewed. `doctor` prints the line |
| `env`, `install` | above |
| any other word | is the project's release's, as `make:entity` or `wf`: the command starts that program in the project's folder, waits for it, and its output and exit are its own. For a word that only reads, the command becomes it. For the Rust engine alone |

The exit is 0 when it was done, 2 when it was refused with nothing written, and 1 for the rest. Once
`qualify` has made its folder, whatever fails is a 1. So is whatever fails once a request that may
write was handed on, unless the answer itself says that nothing was written. A
refusal has one word on the error stream: those of `CONTRACT.md` and `crates/adapter/PROTOCOL.md`, and

| Word | Means |
|---|---|
| `adapter-missing` | a release is known and has no program that works on its projects, or it may not be started |
| `adapter-differs` | that program has other bytes than were installed |
| `unqualified` | the release was not seen to work here, or something it was seen with is another now |
| `unsettled` | a request in this project is open, and nobody knows what came of it |
| `id-taken` | the id is of another request |
| `not-done` | the request of this id was settled as not done. A retry has an id of its own |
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

`fixtures/platform-2` has what each word says, on two fictional engines whose programs are scripts. They
show who is asked and what is refused, and nothing of a real engine at work. None of them qualifies a
release, for a script cannot be qualified. `fixtures/platform-1` is what was said before a release had
to be, and never changes; `platform-2/changed.json` names each step that says something else, and why.
