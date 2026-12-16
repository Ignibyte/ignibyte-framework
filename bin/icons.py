"""Writes the icons an app may name, from the package that draws them.

`just icons` runs it on the trial's `lucide-react`: a line for each icon, its
name and then each older name the package still exports it by. A name whose
component is not its own words in Pascal case stops it, since `ignibyte` writes
the import by that rule. A name the gate's spelling lane reads as misspelled is
left out, and said: nothing is waived for an icon.
"""

import json
import pathlib
import re
import subprocess
import sys


def misspelled(path: str) -> set[str]:
    """The words of `path` the spelling lane would refuse."""
    run = subprocess.run(["typos", "--format", "json", path], check=False, capture_output=True, text=True)
    lines = [json.loads(line) for line in run.stdout.splitlines()]
    return {line["typo"] for line in lines if line["type"] == "typo"}


def main() -> int:
    """Writes the names in `sys.argv[1]` to `sys.argv[2]`."""
    source = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
    icons: dict[str, set[str]] = {}
    for names, file in re.findall(r"export \{ ([^}]*) \} from '\./icons/([a-z0-9-]+)\.mjs'", source):
        exported = {name.removeprefix("default as ") for name in names.split(", ")}
        icons.setdefault(file, set()).update(exported)
    lines = []
    for icon, exported in sorted(icons.items()):
        own = "".join(word[:1].upper() + word[1:] for word in icon.split("-"))
        if not {own, f"{own}Icon"} <= exported:
            print(f"{icon}: the package does not export `{own}` and `{own}Icon`", file=sys.stderr)
            return 1
        older = sorted(
            name
            for name in exported - {own}
            if not name.startswith("Lucide") and not name.endswith("Icon")
        )
        lines.append(" ".join([icon, *older]))
    if not lines:
        print("the package exports no icon this reads", file=sys.stderr)
        return 1
    target = pathlib.Path(sys.argv[2])
    target.write_text("\n".join(lines) + "\n", encoding="utf-8")
    wrong = misspelled(sys.argv[2])
    kept = []
    for line in lines:
        icon, *older = line.split(" ")
        out = [name for name in [icon, *older] if any(word in name for word in wrong)]
        if out:
            print(f"left out: {', '.join(out)}")
        if icon not in out:
            kept.append(" ".join(name for name in [icon, *older] if name not in out))
    target.write_text("\n".join(kept) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
