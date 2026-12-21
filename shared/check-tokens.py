#!/usr/bin/env python3
"""Fail when a prototype uses a raw design value instead of a token.

Usage: python3 check-tokens.py [path ...]   (default: every prototypes/*/index.html and shared/components.css)
Raw values are allowed only in shared/tokens.css. A line that draws CONTENT (test images, demo layers),
not UI, may end with the marker  tokens-ok  to be skipped, or sit between  tokens-ok-begin  and  tokens-ok-end . Exit code 1 on any finding.
"""
import re, sys, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
RULES = [
    ("colour",      re.compile(r"#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(")),
    ("radius",      re.compile(r"border-radius:\s*(?!var\(|0[;}\s]|50%|inherit)[^;}]+")),
    ("font-family", re.compile(r"font-family:\s*(?!var\(|inherit)[^;}]+")),
    ("font size",   re.compile(r"font(?:-size)?:[^;}]*?\b\d+(?:\.\d+)?px(?![^;}]*var\(--font)")),
    ("duration",    re.compile(r"transition:[^;}]*\b\d+m?s\b")),
    ("shadow",      re.compile(r"box-shadow:\s*(?!none)[^;}]+")),
]
SKIP_FILES = {"tokens.css"}

def check(path):
    bad = []
    text = path.read_text(encoding="utf-8")
    skip = False
    for n, line in enumerate(text.splitlines(), 1):
        if "tokens-ok-begin" in line: skip = True
        if "tokens-ok-end" in line: skip = False; continue
        if skip: continue
        if "tokens-ok" in line or line.lstrip().startswith(("//", "/*", "*", "<!--")):
            continue
        for name, rx in RULES:
            m = rx.search(line)
            if m:
                bad.append(f"{path.relative_to(ROOT)}:{n}: raw {name}: {m.group(0)[:60]}")
    return bad

def main(args):
    files = [pathlib.Path(a) for a in args] or sorted(ROOT.glob("*/index.html")) + [ROOT / "shared" / "components.css"]
    found = []
    for f in files:
        if not f.is_file():
            found.append(f"Missing design input: {f}")
            continue
        if f.name in SKIP_FILES:
            continue
        found += check(f.resolve())
    for b in found:
        print(b)
    print(f"{len(found)} raw value(s) found" if found else "OK: tokens only")
    return 1 if found else 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
