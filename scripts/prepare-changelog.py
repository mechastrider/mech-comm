"""Extract notes at the build ref, then promote matching notes on main."""

import argparse
from datetime import datetime, timezone
from pathlib import Path
import re


def section(text, name):
    heading = re.search(rf"^## \[{re.escape(name)}\](?: - \d{{4}}-\d{{2}}-\d{{2}})?$", text, re.M)
    if heading is None:
        return None
    following = text[heading.end():]
    body = re.split(r"^## ", following, maxsplit=1, flags=re.M)[0].strip()
    if not re.search(r"^- \S", body, re.M):
        raise SystemExit(f"CHANGELOG section [{name}] has no entries")
    return heading.end(), body + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="Release tag including the leading v")
    parser.add_argument("notes", type=Path, help="UTF-8 release notes from the build ref")
    parser.add_argument("--promote", type=Path, metavar="CHANGELOG",
                        help="Promote entries in the main checkout using the saved notes")
    args = parser.parse_args()
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?", args.version):
        parser.error("Expected a release tag such as v0.1.0-alpha.3")
    version = args.version[1:]
    path = args.promote or Path("CHANGELOG.md")
    text = path.read_text(encoding="utf-8")
    released = section(text, version)
    selected = released or section(text, "Unreleased")
    if selected is None:
        raise SystemExit(f"Missing [{version}] and [Unreleased] in {path}")
    end, notes = selected
    if args.promote is None:
        args.notes.write_text(notes, encoding="utf-8")
        return
    if notes != args.notes.read_text(encoding="utf-8"):
        raise SystemExit("Release notes differ from the build ref. Prepare the version section on main and retry.")
    if released is None:
        date = datetime.now(timezone.utc).date()
        path.write_text(f"{text[:end]}\n\n## [{version}] - {date}{text[end:]}", encoding="utf-8")


if __name__ == "__main__":
    main()
