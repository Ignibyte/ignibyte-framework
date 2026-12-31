# A run of one change, version 1

This is the format in which one engine tells how a change went from its plan to its end,
`ignibyte.workflow/1`, for a writer in any language. The engine's own record stays its authority: an
exchange is made of it, and changes nothing there.

- `ignibyte-parity workflow project <app> <run> [--revision <commit>] --out <file>` makes one of our own
  engine's record. The file is private, as every output of this tool.
- `ignibyte-parity workflow read <file>` holds one to itself. `--from <app>` holds it to its native record
  too: it is made again from there, and must be the same.
- `ignibyte-parity workflow compare <one> <other>` names where two differ.

The exit is 0 when it was done or nothing differs, 1 when something does, and 2 when a record or an
exchange was refused.

## What it shows, and what it does not

**That an exchange agrees with itself is not where it came from.** `read` finds a missing predecessor, two
revisions in one seal, a review of other pages, tests that are gone and an edited part. Someone who writes
a whole exchange anew, with its summary, passes `read`. Only `--from`, with the native record at hand,
shows its provenance, and what `read` prints says which of the two was done.

**That nothing differs is no pass.** A reviewer gives that.

A phase that passed is the engine's own check. It is never told as an inspection, and no exchange of this
version shows that a second person looked: `independence` is always `not established`.

## The file

One JSON object. A field that is not named here is refused.

| Field | Is |
|---|---|
| `format` | `ignibyte.workflow/1` |
| `engine`, `revision` | the engine as its manifest names it, and its own commit, `git:<40 hex>`, or `unrecorded` |
| `run`, `base` | the run's name, and the whole commit of the application that its last beginning is on |
| `sources` | each file it was made of, by its path in the application, with its digest. An engine names its own. Ours are `runs/<run>.run.jsonl`, and `.review.jsonl` and `.seen.jsonl` when there is a review or a round of tests |
| `transitions` | what happened, in order, below |
| `reviews` | each request for a review, in order, below |
| `observations` | each round of tests, in order, one that failed too, below |
| `seal` | what stands at its end, below |
| `summary` | the digest of everything else, below |

A digest is `sha256:<64 hex>`. A name is one word of ASCII letters, digits and `_-./:{}#*+`, 200 bytes at
most. **What a person wrote is never in an exchange**: a reason, a note and who decided go by their
digest, a proof or an address that is no name as `withheld:<digest>`, and an agent's session as
`sitting:<digest>`. What the native record does not have is `unrecorded`, and is not guessed.

### `transitions`

| Field | Is |
|---|---|
| `nth`, `line`, `at` | its place from 1, the digest of the native line, which no other line of the exchange has, and when, as the record has it |
| `native`, `kind` | the engine's own word, and `begun`, `passed`, `held`, `reopened`, `abandoned` or `other` |
| `phase` | `plan`, `code`, `test`, `document`, `complete`, or `null` |
| `to`, `attempt` | where the run stood after it (a phase, `completed`, `abandoned`), and the attempt, from 1. A beginning and each reopening begin one |
| `actor` | `sitting:<digest>` or `unrecorded` |
| `base` | of `begun` alone: the whole commit |
| `tree`, `promise` | of `passed`: the digests of the application it was judged on and of what was promised |
| `evidence` | names. A `passed` has one at least, or `unrecorded` alone, below. `seen:<line>` leads from a pass of test to its round, `review:<line>` from a pass of complete to its decision, and `asks:review` says that a plan promised a review |
| `because` | the digest of the reason; `held`, `reopened` and `abandoned` have one |
| `voided` | of a `passed`: the place of the reopening that ended it, or `null` |

The phases pass in their order. Test, document and complete pass on the tree that code passed on, and on
one promise. `rustal_wf` holds this for a run of either engine.

### `reviews`

`line`, `name`, `sight`, `decision` and `is_current`. The `sight` is `run`, `base`, `attempt` (its digits as a text, with no zero before them), `tree`,
`promise` and `pages`, a digest of what was to be looked at. The documents of that attempt passed on that
tree, promise and base. The `name` is the digest of these lines, each ended by a line feed: the request's
place from 1, then `run`, `base`, `attempt`, `tree`, `promise` and `pages`.

A `decision` has `line`, `request` (the name), `is_accepted`, `by` and `because` (digests, never of nothing) and
`how`: `attested`, somebody's word that they looked, or `scripted`, a program's. It is `null` for one that
nobody decided. A request is current when it is the last and is of the run as it stands. A reopening ends
it, also when the application is afterwards the same to the byte.

### `observations`

`line`, `attempt`, `tree`, `promise`, `programs` (`name`, `version` or `null`, `hash` or `null`) and `tried` (`name`,
`held`), in which no name stands twice. A pass of test stands on the last round of its attempt, all of it
held. An earlier one may have failed, and is kept.

What a pass of test names is held to where it was seen: `scenario:<name>` is among what its round tried,
under that name; `check:scenarios` and `check:audit` are a round that tried a `scenario:` or an `audit:`; any
other `check:<name>` is in the evidence of the code pass it stands on. It names nothing else but its round.

### `seal`

`state` (`completed`, `abandoned`, `open`), `last` (the last native line), `mechanical` (the places of the passes that
stand and name what they stood on), `unnamed` (of those that stand and do not), `tests` (the line of the round that stands, or `unrecorded`), `inspection` (`none`, `stale`, `waiting`,
`refused`, `accepted`) and `independence` (`not established`). Each follows from the rest.

A record from before rounds and reviews were kept has no such line. Its `tests` are `unrecorded` and its
`inspection` is `none`: that is a limit of the record, and no fault of the run.

An older record may also have a pass with no name of what it stood on. Its `evidence` is then
`["unrecorded"]`: the run moved on by it, and nothing says that anything was verified. It is in `unnamed` and
never in `mechanical`. That is refused of a record with a round, a review or the promise of one, which has
the names. A pass with an empty `evidence` is refused.

A record whose last lines were cut off cannot be told from a run that is still open, and is read as that:
its `state` is `open`, so it seals nothing. A `completed` seal over such lines is refused, and so is a
record that lacks a line between two others.

### `summary`

The digest of the whole object with `summary` as `""`, in UTF-8: no blank between its parts, the names of
each object in the order of their bytes, and each text escaped as JSON must, `/` and what is not ASCII as
they are.

## What is compared

Each phase that was passed, held or reopened, with its attempt; each line of the record by its native word,
its actor and its evidence; each round of tests, by its place and its attempt, with its programs; each
review with who decided and how; and the seal. A digest is an engine's own, so trees, promises and people are
compared by the order in which a run first meets them. Times and hashes of lines are not compared.
