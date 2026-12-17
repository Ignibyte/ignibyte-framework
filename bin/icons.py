"""Writes the icons an app may name, from the package that draws them.

`just icons` runs it on an unpacked `lucide-static`: a line for each icon, its
name and what is drawn, a tab between them. One drawn as another that comes
before it has `=` and that one's name. The license goes with them, in the first
lines.
"""

import json
import pathlib
import re
import sys

# What a drawing may be made of: an element of SVG's shapes, with plain values.
SHAPE = re.compile(r'<(?:circle|ellipse|line|path|polygon|polyline|rect)(?: [a-z0-9]+="[^"<>&]*")+ />')


def main() -> int:
    """Writes the icons in the folder `sys.argv[1]` to `sys.argv[2]`."""
    folder = pathlib.Path(sys.argv[1])
    version = json.loads((folder / "package.json").read_text(encoding="utf-8"))["version"]
    terms = (folder / "LICENSE").read_text(encoding="utf-8").splitlines()
    lines = [f"# lucide-static {version}, by bin/icons.py\n"]
    lines += [f"# {line}".rstrip() + "\n" for line in terms]
    said, drawn = len(lines), {}
    for file in sorted((folder / "icons").glob("*.svg")):
        text = file.read_text(encoding="utf-8")
        name = re.search(r'class="lucide lucide-([a-z0-9-]+)"', text)
        inner = text.split("\n>", 1)[1].rsplit("</svg>", 1)[0]
        shapes = SHAPE.findall(inner)
        if name is None or "".join(shapes) != re.sub(r"\s*\n\s*", "", inner):
            print(f"{file.name}: it holds more than shapes", file=sys.stderr)
            return 1
        drawing = "".join(shapes).replace(" />", "/>")
        older = drawn.setdefault(drawing, file.stem)
        lines.append(f"{file.stem}\t{drawing if older == file.stem else '=' + older}\n")
    pathlib.Path(sys.argv[2]).write_text("".join(lines), encoding="utf-8")
    print(f"{len(lines) - said} icons, {len(drawn)} drawings")
    return 0


if __name__ == "__main__":
    sys.exit(main())
