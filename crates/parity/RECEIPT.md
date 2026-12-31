# What a gate is enough for

`ignibyte-parity receipt` reads one gate of this repository and says what it stands for. It runs no lane
and gives no pass: `bin/delivery.py` judges a commit and a push, by the rules of the constitution.

- `ignibyte-parity receipt <log> --receipt <file>` reads the log of `bin/gate.sh` and the receipt that the
  log names. `--for milestone` refuses a gate that is not enough for one, `--tool <name>=<file>` holds a
  program to the one that ran, and `--claim <proof>` tells one proof alone.
- `ignibyte-parity receipt --claim <proof>` tells what a proof claims with no gate at hand, and says that
  nobody has shown here that it was proved.

The exit is 0 when all of it is known and the tree is the one that is here, 1 when it was read and
something is stale or unrecorded, each on a line that begins `open:`, and 2 when it was refused.

## What it is read from

| Line of the log | Says |
|---|---|
| `delivery: <tickets> of <section>, a feature gate`, then `delivery: affected: <case>` for each case, or `none` | a feature's gate says them before its first lane, and no other gate does |
| `gate-result: <lane> passed` | the lane ran and was green. One that is missing, red, twice there or out of its order refuses the whole log |
| `gate-tool: <name> <sha256> <lanes> <version>` | the program, by its bytes, with the lanes of this gate that ran it |
| `gate-tool: <name> unrecorded` | no lane of this gate ran it, or its bytes are not known |
| `gate-seal: <scope> <fingerprint> <head> <sha256>` | how wide the gate was, the tree it began and ended on, the commit under it, and its receipt |
| `proved`, `refused` | a proof that held, and its planted break, which did not |

**A file on the disk is not a program that ran.** `bin/tools.sh` notes what this tree builds as each lane
that built and ran it ends. It tells the program only when each of those lanes ran the same bytes and they
are there at the end. A trial built last week, or in no lane of this gate, is `unrecorded`. The browser is the one that the packages
of the lanes that passed name. The lane `affected` is told no program: its cases differ from gate to gate.

**A receipt is of one gate, whole.** A feature's gate runs the first seventeen lanes and the cases of one
delivery, so it is never read as a full one, and lines of two gates are refused. A feature's log must
begin with its `delivery:` lines, and they and the receipt must say the same tickets, section and cases, in
the same order. A full gate's log, or an older one, that has such a line is refused. A log from before
TICKET-191 names no receipt, and one from before TICKET-135 no program: both are read, and say so.

A feature's receipt names its checks: a `result` for each requirement, with the check and its evidence by
hash, and a `ran` for each of those checks, with the content it ran on. The two must name the same checks,
each of a ticket the receipt names, and each ticket has one. One check may stand for several requirements.

**What is sealed, and what is not.** The seal is over the scope, the tree, the commit and the receipt's
bytes. The times, the programs and the proofs are the log's own words, and nothing in the receipt binds
them. A line that is out of its place, there twice or against another is refused. Someone who puts a line
where the gate would have, in its form, is not found out. The first seventeen lanes print the same in either
gate, so a log whose lanes were taken from another gate, under the right header and before the right seal, reads
the same as a true one. To know, run the lane again on that tree.

## What a proof is worth

A claim is the proof's own doc, and what it takes for given is read from its body: a bound, an assumption,
an axiom. `claims.toml` adds what the proof says nothing of, and the named test that shows it, or that none
does. It is read from the same checkout as the proofs, never from the program, which may be older. A proof
with no row there is refused, and so is a row whose proof or whose test is gone.

No proof establishes what HTTP, the database or a browser does. A `related test` is where that is shown, and
is a link alone: it is there, and nothing here infers that it ran. The lanes `app`, `scenarios` and
`browser` are those that run such tests, and a feature's gate runs only its own cases, which its receipt
names. The
claims are told only when the tree is the one that is here, for the sources that hold them are read here.
