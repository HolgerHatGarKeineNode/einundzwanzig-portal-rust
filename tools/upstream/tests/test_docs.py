"""Docs pages as sections and the diff between two versions (lib/docs.py)."""

import unittest

import helpers  # noqa: F401
from lib import docs

PAGE = """# Encryption

Intro text.

<a name="configuration"></a>
## Configuration

Set the key.

```rust
#[laravel::input]
## not a heading inside a fence
```

<a name="querying"></a>
### Querying encrypted columns

Hash it yourself.

## Testing

Use a fake key.
"""


class Sections(unittest.TestCase):
    def test_keys_from_anchor_or_slug_and_fences_ignored(self):
        sections = docs.parse_sections(PAGE)
        self.assertEqual([s.key for s in sections], ["", "encryption", "configuration", "querying", "testing"])
        self.assertIn("## not a heading inside a fence", sections[2].lines)

    def test_subtree(self):
        sections = docs.parse_sections(PAGE)
        self.assertEqual(docs.subtree_keys(sections, "configuration"), {"configuration", "querying"})
        self.assertEqual(docs.subtree_keys(sections, "querying"), {"querying"})

    def test_duplicate_headings_get_distinct_keys(self):
        keys = [s.key for s in docs.parse_sections("## Example\na\n## Example\nb\n")]
        self.assertEqual(len(keys), len(set(keys)))


class Diff(unittest.TestCase):
    def test_identical_page_is_no_change(self):
        self.assertIsNone(docs.diff_page("docs/e.md", PAGE, PAGE))

    def test_added_and_changed_sections(self):
        new = PAGE.replace("Hash it yourself.", "Hash it yourself.\n\nOr use a blind index.").replace(
            "## Testing", '<a name="blind"></a>\n### Blind indexes\n\nNew text.\n\n## Testing')
        change = docs.diff_page("docs/e.md", PAGE, new)
        by_key = {s.key: s for s in change.sections}
        self.assertEqual(by_key["querying"].status, "changed")
        self.assertEqual(by_key["querying"].added_lines, ["Or use a blind index."])
        self.assertEqual(by_key["blind"].status, "added")
        self.assertIn("New text.", by_key["blind"].added_lines)
        self.assertNotIn("configuration", by_key)

    def test_removed_and_new_pages(self):
        changes = docs.diff_docs({"docs/a.md": "# A\n", "docs/b.md": "# B\n"}, {"docs/b.md": "# B\n", "docs/c.md": "# C\n"})
        self.assertEqual([(c.page, c.status) for c in changes], [("docs/a.md", "removed"), ("docs/c.md", "added")])

    def test_added_text_of_release_notes(self):
        self.assertEqual(docs.added_text("# Log\n\n## 0.1.3\n- a\n", "# Log\n\n## 0.1.4\n- b\n\n## 0.1.3\n- a\n"),
                         ["## 0.1.4", "- b"])
        self.assertEqual(docs.added_text("x", None), [])


if __name__ == "__main__":
    unittest.main()
