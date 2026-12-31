#!/usr/bin/env python3
"""What a gate has shown, and what that is enough for (CONSTITUTION §0).

    delivery.py cases <case>…                     the cases, each held to its form and to its target
    delivery.py begin <state> <start> <head>      before `gate.sh --feature`: may this delivery take it?
    delivery.py seal <scope> <start> <head> <state|-> <receipt> <lane>…    writes the receipt
    delivery.py commit <message file|->           judges a commit by the receipt
    delivery.py push <remote> <branch>            judges a push by it

bin/gate.sh writes a receipt with it, and the guard judges with it, so that the format
and the lists of lanes stand here alone. Exit 0 is yes. Exit 2 is a refusal, one line on
stderr: the constitution's section, a tab, and why.

A `full` receipt is of every lane and is enough for any delivery. A `feature` receipt is
of the first seventeen, of the cases its change affects, and of the final content. It is
enough for one delivery alone, when the planning records say so again at the commit and at
the push. What they are to say is asked of docs/planning/parity/check.py, as data: nothing
they hold is ever run. Where they cannot be asked, only a full receipt is enough.

This is a discipline and no wall: who may edit this file may edit the guard.
"""

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLANNING = ROOT / "docs/planning/parity/check.py"
RECEIPT = "ignibyte-gate-receipt"

FIRST = ("shell", "guard", "secrets", "typos", "fmt", "clippy", "doc", "pins", "deny", "proofs",
         "drift", "detectors", "surface", "trace", "tsc", "lint", "likeness")
LANES = {"full": (*FIRST, "app", "scenarios", "browser", "receipt"), "feature": (*FIRST, "affected", "receipt")}

HASH = r"[0-9a-f]{64}"
TICKET = r"TICKET-\d+"
# Each line of a receipt: its form, and whether a full one and a feature one has it, and how often.
LINES = {
    "fingerprint": (HASH, "once", "once"),
    "head": (r"[0-9a-f]{40}|none", "once", "once"),
    "written": (r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ", "once", "once"),
    "scope": (r"full|feature", "once", "once"),
    "lanes": (r"[a-z]+( [a-z]+)*", "once", "once"),
    "tickets": (rf"{TICKET}(, {TICKET})*", "never", "once"),
    "section": (r"PAR-\d+", "never", "once"),
    "plan": (HASH, "never", "once"),
    "case": (r"\S.*", "never", "any"),
    # One for each required check of each requirement: its evidence, by its bytes.
    "result": (rf"\d+/REQ-\d+ \d+/V-\d+ {HASH}", "never", "some"),
    # One for each of those checks: the content it ran on, and why it holds for the final one.
    "ran": (rf"\d+/V-\d+ {HASH} {HASH}", "never", "some"),
}

# A case is one of these forms and nothing else. It is never handed to a shell as text.
NAME = r"[a-z0-9]+(?:-[a-z0-9]+)*"
CASE = re.compile(rf"app|audit|scenarios(?: {NAME}(?:/{NAME})?)?"
                  rf"|browser(?: (?:functional|visual|audit)(?:/{NAME}\.spec\.ts)?)?")
# What a page of the trial is drawn from.
LOOK = ("trial/resources/", "trial/pages/", "trial/public/", "trial/look.toml", "trial/src/page/", "trial/modules/")


class Refused(Exception):
    def __init__(self, section, why):
        super().__init__(why)
        self.section = section


def require(ok, section, why):
    if not ok:
        raise Refused(section, why)


def git(*args, env=None, strip=True):
    done = subprocess.run(["git", "--no-optional-locks", *args], cwd=ROOT, capture_output=True, text=True,
                          env={**os.environ, **(env or {})})
    require(done.returncode == 0, "§15", f"`git {' '.join(args)}` failed: {done.stderr.strip()}")
    return done.stdout.strip() if strip else done.stdout


def fingerprint(*rev):
    done = subprocess.run(["/bin/bash", str(ROOT / "bin/fingerprint.sh"), *rev], cwd=ROOT, capture_output=True, text=True)
    require(done.returncode == 0 and re.fullmatch(HASH, done.stdout.strip()), "§0",
            f"bin/fingerprint.sh failed: {done.stderr.strip()}")
    return done.stdout.strip()


def head():
    done = subprocess.run(["git", "rev-parse", "--verify", "-q", "HEAD"], cwd=ROOT, capture_output=True, text=True)
    return done.stdout.strip() or "none"


# --- The cases a change affects ----------------------------------------------------------------

def there(path):
    return (ROOT / path).is_file() and not (ROOT / path).is_symlink()


def cases(given):
    """The cases, each once, in the order they were given. One of another form, or whose target
    is not there, is refused: a name that matches nothing would run nothing and look green."""
    for case in given:
        require(CASE.fullmatch(case), "§0", f"`{case}` is no case: app, audit, scenarios [<capability>[/<scenario>]], "
                                            "browser [functional|visual|audit[/<file>.spec.ts]]")
        suite, _, target = case.partition(" ")
        if suite == "browser" and "/" in target:
            require(there(f"tests/browser/{target}"), "§0", f"`{case}` names no spec that is there")
        if suite == "scenarios" and target:
            capability, _, one = target.partition("/")
            folder = ROOT / "trial/tests/product" / capability
            found = there(f"trial/tests/product/{target}.spec.ts") if one else any(folder.glob("*.spec.ts"))
            require(found, "§0", f"`{case}` names no scenario that is there")
    return list(dict.fromkeys(given))


def covers(case, need):
    return need == case or need.startswith((case + " ", case + "/"))


def changes():
    """Every path that differs from HEAD, untracked ones too, and whether it is there still. A
    renamed file is one that has gone and one that is new."""
    words = git("diff", "--name-status", "--no-renames", "-z", "HEAD", "--", strip=False).split("\0")
    found = {path: there(path) for path in words[1::2]}
    for path in git("ls-files", "--others", "--exclude-standard", "-z", strip=False).split("\0"):
        if path:
            found[path] = True
    return found


def floor(changed):
    """What the change itself asks for, whatever the plan says: each case, by the path that asks
    for it; and each spec that is gone, which nothing can run and the plan has to name."""
    needs, gone = {}, []
    for path, is_there in sorted(changed.items()):
        spec = re.fullmatch(r"tests/browser/((?:functional|visual|audit)/[^/]+\.spec\.ts)", path)
        drawn = re.match(r"tests/browser/([a-z]+)/__screenshots__/([^/]+\.spec\.ts)/", path)
        scenario = re.fullmatch(r"trial/tests/product/([^/]+/[^/]+)\.spec\.ts", path)
        need = None
        if (spec or scenario) and not is_there:
            gone.append(path)
        elif spec:
            need = f"browser {spec[1]}"
        elif scenario:
            need = f"scenarios {scenario[1]}"
        elif drawn:
            # A baseline whose spec is gone too is told with it.
            need = f"browser {drawn[1]}/{drawn[2]}" if there(f"tests/browser/{drawn[1]}/{drawn[2]}") else None
        elif path.startswith("tests/browser/"):
            need = "browser"
        elif path.startswith("trial/tests/product/"):
            need = "scenarios"
        elif path.startswith(LOOK):
            need = "browser visual"
        elif path == "bin/new-app.sh" or path.startswith("crates/recipes/recipes/app/"):
            need = "app"
        if need:
            needs.setdefault(need, path)
    return needs, gone


# --- What planning says ------------------------------------------------------------------------

def planning():
    """The one delivery that is at work or waits for its push, as the planning records have it."""
    require(PLANNING.is_file(), "§3", "a feature receipt needs the planning records, which are not here: "
                                      "run `bin/gate.sh --diff`")
    done = subprocess.run([sys.executable, "-IB", str(PLANNING), "--authority"], cwd=ROOT, capture_output=True, text=True)
    require(done.returncode == 0, "§3", f"the planning records do not hold: {(done.stderr or done.stdout).strip()}")
    try:
        said = json.loads(done.stdout)
        forms = {"tickets": list, "state": str, "status": str, "section": str, "requires": str, "gate": str, "why": str,
                 "plan": str, "cases": list, "told": str, "owed": list, "required": list, "passed": list, "ran": dict}
        whole = isinstance(said, dict) and all(isinstance(said.get(key), form) for key, form in forms.items())
    except json.JSONDecodeError:
        whole = False
    require(whole, "§3", "the planning records gave no answer that can be read")
    require(said["requires"] == "feature", "§3", f"this delivery needs the full gate, `bin/gate.sh --diff`: {said['why']}")
    require(said["gate"] == "feature", "§3", "the plan asks for the full gate, `bin/gate.sh --diff`")
    require(not said["owed"], "§7", f"no pass yet: {', '.join(said['owed'])}")
    return said


def bound(said):
    """What a receipt is bound to: one result for each required check, the newest that passed,
    and one record for each check of what it ran on. None may be missing."""
    newest = {(requirement, check): evidence for requirement, check, evidence in said["passed"]}
    required = {tuple(one) for one in said["required"]}
    require(required, "§7", "the plan has no required check")
    lost = sorted(" ".join(one) for one in required if one not in newest)
    require(not lost, "§7", f"no pass: {', '.join(lost)}")
    untold = sorted({check for _, check in required if check not in said["ran"]})
    require(not untold, "§7", f"nothing says what content was tested by {', '.join(untold)}")
    return sorted(f"{one[0]} {one[1]} {newest[one]}" for one in required), records(said, required)


def records(said, required):
    return sorted(f"{check} {said['ran'][check][0]} {hashlib.sha256(said['ran'][check][1].encode()).hexdigest()}"
                  for check in {check for _, check in required})


def begin(state, start, was):
    said = planning()
    require(said["state"] == "active" and said["status"].startswith("Phase 2 — Code PASS"), "§3",
            f"the feature gate stands in Test, and the pair says `{said['status']}`")
    bound(said)
    for check, (content, why) in sorted(said["ran"].items()):
        require(content == start or why.strip("—- "), "§7",
                f"{check} ran on {content[:12] or 'nothing told'}, which is not the final content, and nothing says why it holds")
    said["cases"] = cases(said["cases"])
    needs, gone = floor(changes())
    for need, path in needs.items():
        require(any(covers(case, need) for case in said["cases"]), "§7", f"`{path}` changed, so `{need}` is to be among the affected cases")
    for path in gone:
        require(path in said["told"], "§7", f"`{path}` is gone, and `## Affected behavior` does not say so by its name")
    # What was judged here is what the lanes are about to read.
    require(fingerprint() == start and head() == was, "§0", "the tree changed as the gate began: run it again")
    said.update(start=start, head=was)
    Path(state).write_text(json.dumps(said))
    print(f"delivery: {', '.join(said['tickets'])} of {said['section']}, a feature gate")
    for case in said["cases"] or ["none"]:
        print(f"delivery: affected: {case}")


def still(results, said):
    """Each sealed result is there as it was. Later evidence beside it takes nothing away."""
    there_now = {" ".join(one) for one in said["passed"]}
    lost = [one for one in results if one not in there_now]
    require(not lost, "§7", f"a result, or its evidence, is not there as it was: {', '.join(lost)}")


def seal(scope, start, was, state, place, ran):
    """Writes the receipt, when the run was whole and nothing it stands on has moved."""
    require(scope in LANES, "§0", f"no scope `{scope}`")
    lanes = LANES[scope]
    missing = [lane for lane in lanes[:-1] if lane not in ran]
    require(not missing, "§0", f"lanes that did not run: {' '.join(missing)}")
    require(tuple(ran) == lanes[:-1], "§0", f"the lanes are not those of a {scope} gate: {' '.join(ran)}")
    now = fingerprint()
    require(now == start, "§0", f"the gated tree changed during the run: it started at {start} and ends at {now}; run the gate again")
    require(head() == was, "§0", f"HEAD moved during the run, from {was}; run the gate again")
    lines = [f"fingerprint {start}", f"head {was}", f"written {datetime.now(timezone.utc):%Y-%m-%dT%H:%M:%SZ}",
             f"scope {scope}", f"lanes {' '.join(lanes)}"]
    if scope == "feature":
        first, said = json.loads(Path(state).read_text()), planning()
        require(first["start"] == start and first["head"] == was, "§0", "the plan was read for another tree than the lanes")
        for key in ("tickets", "section", "plan", "cases", "required", "ran", "state"):
            require(said[key] == first[key], "§3", f"the plan changed during the run: its {key}")
        results, ran_on = bound(first)
        still(results, said)
        lines += [f"tickets {', '.join(first['tickets'])}", f"section {first['section']}", f"plan {first['plan']}"]
        lines += [f"case {case}" for case in first["cases"]] + [f"result {one}" for one in results]
        lines += [f"ran {one}" for one in ran_on]
    text = "\n".join(lines) + "\n"
    parsed(text)
    with tempfile.NamedTemporaryFile("w", dir=Path(place).parent, prefix=f".{RECEIPT}.", delete=False) as beside:
        beside.write(text)
    os.replace(beside.name, place)
    # The run's log names this very receipt, so that planning can tell it from another green run's.
    print(f"gate-seal: {scope} {start} {was} {hashlib.sha256(text.encode()).hexdigest()}")


# --- The two walls -----------------------------------------------------------------------------

def parsed(text):
    """A receipt's lines by their name. Any that is not of the form is refused."""
    found = {}
    require(text.endswith("\n"), "§0", "the gate receipt is cut short")
    for line in text.removesuffix("\n").split("\n"):
        key, _, value = line.partition(" ")
        require(key in LINES and re.fullmatch(LINES[key][0], value, re.ASCII), "§0", f"the gate receipt has a line that is not one of its own: `{line[:80]}`")
        found.setdefault(key, []).append(value)
    require(len(found.get("scope", [])) == 1, "§0", "the gate receipt says no scope, or says it twice: run the gate again")
    scope = found["scope"][0]
    for key, (_, *often) in LINES.items():
        count, wanted = len(found.get(key, [])), often[scope == "feature"]
        good = {"once": count == 1, "never": count == 0, "some": count > 0, "any": True}[wanted]
        require(good, "§0", f"a {scope} receipt has `{key}` {count} times")
    require(tuple(found["lanes"][0].split(" ")) == LANES[scope], "§0", f"the gate receipt has not the lanes of a {scope} gate")
    try:
        datetime.strptime(found["written"][0], "%Y-%m-%dT%H:%M:%SZ")
    except ValueError:
        require(False, "§0", "the gate receipt was written at no moment")
    return {key: values if key in ("case", "result", "ran") else values[0] for key, values in found.items()}


def receipt():
    path = Path(git("rev-parse", "--absolute-git-dir")) / RECEIPT
    require(path.is_file() and not path.is_symlink(), "§0", "no gate receipt. Run the gate this delivery needs (in the background) to green.")
    return parsed(path.read_text())


def staged():
    """The fingerprint of what a commit would take, read on a copy of the index."""
    index = ROOT / git("rev-parse", "--git-path", "index")
    with tempfile.TemporaryDirectory(prefix="ignibyte-staged-") as folder:
        copy = Path(folder) / "index"
        if index.is_file():
            shutil.copyfile(index, copy)
        return fingerprint(git("write-tree", env={"GIT_INDEX_FILE": str(copy)}))


def delivers(message, tickets):
    lines = [line for line in message.splitlines() if line.startswith("Delivers:")]
    require(lines == [f"Delivers: {tickets}"], "§3", f"the message does not say `Delivers: {tickets}`, once")


def feature(held):
    """Asks planning again what this delivery needs, and holds what was sealed to what is there."""
    said = planning()
    require(said["state"] == "pending", "§3", "the delivery is not closed yet: finish /pipeline:document first")
    require(", ".join(said["tickets"]) == held["tickets"], "§3", f"the receipt is of {held['tickets']}, and what is delivered is {', '.join(said['tickets'])}")
    require(said["section"] == held["section"], "§3", f"the delivery is of {said['section']} now, and its receipt of {held['section']}")
    require(said["plan"] == held["plan"], "§3", "the plan is not the one the gate was run on")
    require(said["cases"] == held.get("case", []), "§3", "the affected cases are not those the gate ran")
    bound(said)
    required = {tuple(one) for one in said["required"]}
    require(sorted(one.rsplit(" ", 1)[0] for one in held["result"]) == sorted(" ".join(one) for one in required),
            "§7", "the receipt has not one result for each required check")
    require(sorted(held["ran"]) == records(said, required), "§7",
            "the receipt has not, for each required check, the content it ran on and why it holds, as planning says them")
    still(held["result"], said)


def commit(message):
    held = receipt()
    require(head() == held["head"], "§0", f"the receipt is of a change of {held['head'][:12]}, and HEAD is {head()[:12]}: run the gate again")
    merging = ROOT / git("rev-parse", "--git-path", "MERGE_HEAD")
    require(not merging.exists(), "§15", "a delivery is one commit, and no merge")
    require(fingerprint() == held["fingerprint"], "§0", "the tree differs from the gate receipt. Run the gate again to green.")
    require(staged() == held["fingerprint"], "§0", "what is staged is not what the gate was run on: stage the whole reviewed change")
    if held["scope"] == "feature":
        feature(held)
        path = Path(message)
        require(path.is_absolute() and path.is_file(), "§15", "name the message's file by its whole path: `git commit -F <file>`")
        delivers(path.read_text(), held["tickets"])


def push(remote, branch):
    held = receipt()
    require(fingerprint("HEAD") == held["fingerprint"], "§0", "HEAD's gated content differs from the gate receipt.")
    require(fingerprint() == held["fingerprint"], "§0", "the working tree has gated changes that are not committed.")
    parents = git("rev-list", "--parents", "-n", "1", "HEAD").split(" ")[1:]
    require(parents == ([] if held["head"] == "none" else [held["head"]]), "§0",
            f"HEAD is not the one commit made on {held['head'][:12]}, which the receipt is of")
    done = subprocess.run(["git", "rev-parse", "--verify", "-q", f"refs/remotes/{remote}/{branch}"], cwd=ROOT, capture_output=True, text=True)
    last = done.stdout.strip()
    if last:
        require(last == held["head"], "§0", f"`{remote}/{branch}` was last seen at {last[:12]}, so this push is not of the one commit the receipt is of")
    else:
        require(held["scope"] == "full", "§0", f"`{remote}/{branch}` was never seen, so a first push needs the full gate")
    if held["scope"] == "feature":
        feature(held)
        delivers(git("log", "-1", "--format=%B", "HEAD"), held["tickets"])


def main(verb, *args):
    if verb == "cases":
        print("\n".join(cases(args)))
    elif verb == "begin" and len(args) == 3:
        begin(*args)
    elif verb == "seal" and len(args) >= 5:
        seal(*args[:5], list(args[5:]))
    elif verb == "commit" and len(args) == 1:
        commit(*args)
    elif verb == "push" and len(args) == 2:
        push(*args)
    else:
        raise Refused("§15", "usage: delivery.py cases | begin | seal | commit | push")


if __name__ == "__main__":
    try:
        main(*(sys.argv[1:] or ["none"]))
    except Refused as fault:
        print(f"{fault.section}\t{fault}", file=sys.stderr)
        sys.exit(2)
    except Exception as fault:  # what cannot be judged is refused
        print(f"§15\tthe receipt could not be judged: {fault!r}", file=sys.stderr)
        sys.exit(2)
