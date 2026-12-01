#!/usr/bin/env python3
"""Check local documentation links, frontmatter and executable-guide coverage."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
pages = list((root / "docs").rglob("*.md"))
for page in [root / "README.md", *pages]:
    text = page.read_text()
    assert text.count("```") % 2 == 0, f"unbalanced fences: {page}"
    if page in pages:
        assert text.startswith("---\n") and "\ntitle:" in text.split("---")[1], page
        assert page.stem.lower() not in {"parity", "compatibility", "differences"}, page
        prose = re.sub(r"```.*?```", "", text.split("---", 2)[2], flags=re.S)
        for line in prose.splitlines():
            assert not line.strip() or line.startswith(("- ", "#", "<")), (
                f"Write guide instructions as lists: {page}: {line}"
            )
        for code in re.findall(r"```rust\n(.*?)```", text, re.S):
            assert not re.search(r"^# |^fn ", code, re.M), f"test wrapper in guide: {page}"
        assert not re.search(r"```rust[^\n]+", text), f"untested Rust fence: {page}"
    for target in re.findall(r"\]\(([^)]+)\)", text):
        if ":" in target or target.startswith("#"):
            continue
        destination = (page.parent / target.split("#")[0]).resolve()
        assert destination.exists(), f"broken link: {page}: {target}"
        if page in pages:
            assert destination.is_relative_to(root / "docs"), (
                f"Use a GitHub blob/main URL outside docs/: {page}: {target}"
            )
print(f"Checked {len(pages)} list-based guide pages, local links and executable Markdown coverage")
