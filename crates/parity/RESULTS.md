# A run of an engine's cases, version 1

This is the format in which one engine's run of the frozen cases is kept, `ignibyte.results/1`, for a
writer in any language. `ignibyte-parity results <folder>` reads one, and `ignibyte-parity join` holds
two engines' runs to each other. The tool runs no other engine: its owner makes the run.

## The folder

`run.jsonl` has one JSON object on a line, written when the thing is known. Every other file is named
in it, or in a case's file, as `{"path": …, "digest": "sha256:<64 hex>"}`, with a path inside the
folder and through no link. A field that is not named here is refused. A run that was stopped is read
as far as its last whole line, and is a run cut short: write the lines as they come, and never at the end.

| `what` | Says | Fields |
|---|---|---|
| `run` | what the run stands on; the first line | below |
| `round` | a round began | `round`, `file`: the state it began with |
| `begun` | a case began | `case`, `files`: its file and each one it imports however far, the runner's config too, by its digest |
| `step` | a step began | `case`, `name`: its words in the model |
| `case` | the case ended | `case`, `file`: what was seen, below |
| `closed` | the round ended | `round`, `file`: the state it left; `runner`: the runner's own report, a list of `case`, `status`, `retry`, `began`, `ms` |
| `fault` | the harness went wrong. It is no case's verdict | `said` |
| `end` | every case ended; the last line | `at`, `cases`: how many |

The first line:

| Field | Is |
|---|---|
| `format` | `ignibyte.results/1` |
| `engine`, `manifest`, `revision` | the engine as its manifest names it, the manifest's SHA-256 as `sha256:…`, and the commit that was run as `git:…`, which the manifest names. When files were laid over that commit, the manifest lists them as `local` and `own` says `laid over the commit`: how many, and one digest of them all. Such a run is of the two together, and never of the commit alone |
| `scope` | `application`, or `fixture` when it ran something made up |
| `attempt`, `after` | from 1; and of a later one, the digest of the `run.jsonl` before it. No attempt is written over |
| `at` | the host's time |
| `control` | `null`, or what was planted, below |
| `conditions` | what the other engine must have the same, by these names: `fixture`, `fixture inputs`, `clock of the app`, `clock of a command`, `clock of node`, `clock of the browser`, `clock of the database` (each with its zone), `database`, `locale of the database`, `node`, `runner`, `browser`, `drivers`, `limits`. More may be told |
| `own` | what is this engine's own: `program`, `tool` (what made the run), `compiler` or `rustc`, `host`, `environment` (its names alone), and more: locks, instruments |
| `settles` | each input the manifest says is absent, by its name there, with what of the run settles it |
| `records` | the kinds of effect it records: `steps`, `assertions`, `commands`, `mails`, `rows`, `sequences`, `files` |
| `aside` | what it does not keep, each with why. Only these may be: `users.password`, `sessions`, `cache`, `cache_locks`, `signatures`, `jobs.payload`, `times` |
| `order` | its rounds, each a `name` of its own and its `cases`, in the order they ran |

## A case

| Field | Is |
|---|---|
| `case` | the name of its file |
| `within` | the app's time when the case before it was over, and when this one was |
| `verdict`, `status`, `ms` | `pass` or `fail`; the runner's word, `passed`, `failed` or `timedOut` |
| `expected` | `starts`, `steps` and `outcome`, from the product's model |
| `steps` | each that ended, its start first and its outcome last: `name`, `held`, `ms` |
| `assertions` | in order: `step` or `null`, `said`, `held` |
| `errors`, `notes` | in the runner's words |
| `commands` | each command of the app's: `words`, `input` in bytes, `exit` or `null`, `ms`, what it `said` by line, the warnings and errors it `logged`, and its `mails`: `to`, `cc`, `bcc`, `subject`, `attachments`, `text` |
| `effects` | `tables`, each with the rows `added`, `removed` and `changed`, by id, and of a change each column before and after; `counts`, of a table whose rows are not kept; `sequences`; `files`, by disk and path, with `size` and `digest`. Each pair is before and after, `null` for none |
| `artifacts` | what a failure left, by its digest |
| `unread` | what could not be read or kept. A case with one is never matched |

A verdict must follow from the rest. A `pass` has every step of the model, each held, and no error; a
`fail` has an error. A case the run was cut in, or never came to, has no file and is `not-run`: it is
no failure. A retry, a case twice, one that is not of the order, and another order are refused.

## What a value is kept as

A **text** where anyone may read it; `{"words", "marks", "signatures"}`, a **digest**, where it may hold
a link or a person's words (a mail's text, a job's data, an error, a log); `{"withheld": <what it holds>}`
where neither may be. No password, key, session, link or folder of the machine is ever written, not
even for a moment.

A text is cut into words and **marked places**. A mark begins at the edge of a run of letters and
digits, never within one:

| Mark | Is | Written |
|---|---|---|
| `time` | `YYYY-MM-DDTHH:MM:SS`, or with a space, with a fraction, `Z` or `+00:00` if there is one; or 10, 13 or 16 digits that count to 2020 to 2040 | as it is; in a digest as `YYYY-MM-DDTHH:MM:SS[.fraction]Z` |
| `own` | `127.0.0.1:<port>` or `localhost:<port>` | as it is |
| `name` | a UUID; 12 hex digits; 32 to 64 letters and digits with a digit among them | `<name n>`, by a number the run gives it when it first meets it, capitals aside |

`words` is the SHA-256 of the text in UTF-8, with each mark's place taken by a zero byte, `name`, `time`
or `own`, and a zero byte. `marks` are the marks in order. Before that, what follows `signature=` is
taken out of each link, for `<dropped>`, and counted in `signatures`.

The state of a round is compared by its bytes: JSON, its keys in order, two spaces for each level.

## A control

A run counts only beside a control of the same `engine`, `manifest`, `revision`, `scope`, `conditions`
and `own`. It shows that this runner can tell a failure. Its `control` names four things of cases:
`sound`, which passes as it is; `planted`, in whose file the text `was` was replaced by `is`, and which
fails by the words `told`, which `is` has and `was` has not; and `stopped`, in a step of which the runner
was stopped. At least one case is never reached. A control is never a result.

## The join

```
ignibyte-parity join --one <manifest> [<run>] --other <manifest> [<run>] [--control <run>]…
                     [--case <name>]… --out <private file>
```

| Word | When |
|---|---|
| `matched` | both sides count, both passed, and all that is compared is the same. **It is no pass**: a reviewer gives that |
| `differs` | both count, and something is not the same. Each place is named |
| `unverified` | it is not known, with every reason |

**A side counts** when its run is whole, of `scope` `application`, no control, with no fault; of its
manifest, its revision and exactly its cases; that manifest's cases are not dated; each absent input is
settled; there is a sound control; and it says every name listed above for `conditions`, `own` and
`records`, and leaves out nothing else than `aside` may. A blank says nothing. What both leave unsaid is
no agreement.

**The two are of one thing** when their `conditions`, their `order`, the state of each round's start,
their kinds of `records` and the names in `aside` are the same. **A case is one** when its file and all
it imports have the same bytes on both sides, and each run was given those. A case that comes after one
whose effects differ, or which did not end, in the same round, began in another state: it is `unverified`.
Two that fail alike are too.

**Compared**: the verdict, the steps, the assertions in order, the first line of each error; each
command's words, input, exit, output, log and mails, in order; every row, column and value, ids too; the
counts, the sequences and the files. **Not compared**: how long anything took, and what `aside` names.

Two values are the same when their words are and each mark is. A `name` stands for one name of the other
run, and for no second one, in the whole run. A `time` is the same moment; or lies, on each side, the
same whole number of hours from that side's own `within`; or is a pair found equal before. `own` is `own`.
Two times that are of neither case, a value kept in another way or withheld, a mail with a file (a run keeps
how many, and not what they hold), and a table that is only counted and not in `aside`, make the case
`unverified`. What is known to differ is told beside it.

The report is `ignibyte.join/1`, and is written to a private place alone. Exit 0 is every case matched, 1
is one that is not, and 2 a refusal, which leaves no report.

A hash shows that a file is the one its writer named. It does not show who ran the cases, or that they
ran: that is for whoever reviews the two.
