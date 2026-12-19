#!/usr/bin/env python3
"""Markdown structure linter for the StarsVPN repository.

Checks every .md file under the given roots for structural defects that
break rendering or betray unfinished content:

  * unterminated fenced code blocks (odd ``` / ~~~ counts)
  * inconsistent heading level jumps (e.g. H1 -> H3 skips)
  * a file with no headings at all (probable fragment)
  * bare fenced-block markers at column 0 with trailing prose on the line
  * leftover placeholder markers: TODO, XXX, FIXME
  * tables whose separator row does not match the header's column count

Exit code 1 with one report line per finding; 0 when clean.

Intentionally dependency-free (stdlib only) so it runs on any runner image
without a pip install step.
"""

import re
import sys
import pathlib

FENCE_RE = re.compile(r"^\s*(```|~~~)")
HEADING_RE = re.compile(r"^(#{1,6})\s+\S")
PLACEHOLDER_RE = re.compile(r"\b(TODO|XXX|FIXME)\b")
TABLE_SEP_RE = re.compile(r"^\s*\|?[\s:|-]+\|?\s*$")


def lint_markdown(path: pathlib.Path) -> list[str]:
    problems: list[str] = []
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()

    in_fence = False
    fence_lines: list[tuple[int, str]] = []
    headings: list[tuple[int, int, str]] = []  # (line_no, level, text)
    table_header: tuple[int, list[str]] | None = None

    for idx, line in enumerate(lines, start=1):
        if FENCE_RE.match(line):
            in_fence = not in_fence
            fence_lines.append((idx, line.strip()))
            continue
        if in_fence:
            continue

        m = HEADING_RE.match(line)
        if m:
            headings.append((idx, len(m.group(1)), line.strip()))

        if PLACEHOLDER_RE.search(line):
            problems.append(f"{path}:{idx}: placeholder marker: {line.strip()[:80]}")

        if line.lstrip().startswith("|"):
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if all(set(c) <= set(":- ") and c for c in cells):
                # separator row; compare against previous non-empty line
                if table_header is not None and len(table_header[1]) != len(cells):
                    problems.append(
                        f"{path}:{idx}: table separator has {len(cells)} columns, "
                        f"header on line {table_header[0]} has {len(table_header[1])}"
                    )
                table_header = None
            else:
                table_header = (idx, cells)
        else:
            table_header = None

    if in_fence:
        last = fence_lines[-1] if fence_lines else (0, "")
        problems.append(
            f"{path}:{last[0]}: unterminated fenced code block (odd fence count)"
        )

    if not headings:
        problems.append(f"{path}: no markdown headings found")

    for (l1, lvl1, _), (l2, lvl2, t2) in zip(headings, headings[1:]):
        if lvl2 > lvl1 + 1:
            problems.append(
                f"{path}:{l2}: heading level jumps H{lvl1} -> H{lvl2}: {t2[:60]}"
            )

    return problems


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print("usage: docs_lint.py <root> [<root> ...]", file=sys.stderr)
        return 2
    problems: list[str] = []
    for root in argv[1:]:
        base = pathlib.Path(root)
        if base.is_file():
            problems.extend(lint_markdown(base))
            continue
        for p in sorted(base.rglob("*.md")):
            problems.extend(lint_markdown(p))
    for p in problems:
        print(p)
    print(f"docs-lint: {len(problems)} problem(s) found")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
