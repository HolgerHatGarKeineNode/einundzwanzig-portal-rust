"""docs/bridges.toml loading, keyword extraction and the coverage rule (lib/registry.py)."""

import os
import shutil
import unittest

import helpers
from lib import registry


def bridge(**kw):
    base = dict(id="x", paths=["src/x.rs"], replaces="", gap="", docs_checked=["docs/a.md"], delete_when="never")
    base.update(kw)
    return registry.Bridge(**base)


class Keywords(unittest.TestCase):
    def test_code_tokens_packages_and_negations(self):
        terms = registry.keywords(bridge(
            replaces="spatie/laravel-ciphersweet ^1.7, Illuminate\\Http\\InteractsWithInput::bearerToken",
            gap="Request::bearer_token splits; Encrypted<T> offers no blind index",
        ))
        for expected in ("ciphersweet", "InteractsWithInput::bearerToken", "bearer_token",
                         "Request::bearer_token", "Encrypted<T>", "blind index"):
            self.assertIn(expected, terms)

    def test_generic_words_are_dropped(self):
        terms = registry.keywords(bridge(gap="no connection; `back` and `trim` differ; truthiness/empty() of 7200"))
        for dropped in ("connection", "back", "trim", "empty", "7200"):
            self.assertNotIn(dropped, terms)

    def test_explicit_keywords_come_first(self):
        terms = registry.keywords(bridge(keywords=["MCP"], gap="no MCP server"))
        self.assertEqual(terms[0], "MCP")

    def test_pattern_boundaries_and_plural(self):
        self.assertTrue(registry.keyword_pattern("blind index").search("Blind indexes"))
        self.assertTrue(registry.keyword_pattern("ascii()").search('"Köln".ascii()'))
        self.assertFalse(registry.keyword_pattern("ascii()").search("to_ascii()"))
        self.assertTrue(registry.keyword_pattern("url::to").search("call `url::to(path)`"))
        self.assertFalse(registry.keyword_pattern("url::to").search("laravel::url::to_string"))
        self.assertFalse(registry.keyword_pattern("bearer_token").search("my_bearer_token_x"))


class Loading(unittest.TestCase):
    def test_missing_field_is_an_error(self):
        root = helpers.make_repo(bridges='framework = "laravel-rust 0.1.3"\n[[bridge]]\nid = "a"\npaths = ["x"]\n')
        self.addCleanup(shutil.rmtree, root)
        with self.assertRaisesRegex(registry.RegistryError, "lacks replaces"):
            registry.load(root)

    def test_duplicate_id_is_an_error(self):
        entry = helpers.BRIDGES.format(framework="0.1.3").split("[[bridge]]")[1]
        root = helpers.make_repo(bridges=helpers.BRIDGES.format(framework="0.1.3") + "[[bridge]]" + entry)
        self.addCleanup(shutil.rmtree, root)
        with self.assertRaisesRegex(registry.RegistryError, "duplicate"):
            registry.load(root)


class Coverage(unittest.TestCase):
    def setUp(self):
        self.root = helpers.make_repo()
        self.addCleanup(shutil.rmtree, self.root)

    def touch(self, rel):
        path = os.path.join(self.root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        open(path, "w").close()

    def append(self, text):
        with open(os.path.join(self.root, "docs", "bridges.toml"), "a") as fh:
            fh.write(text)

    def test_covered_tree_passes(self):
        result = registry.coverage(registry.load(self.root), self.root)
        self.assertTrue(result.ok)
        self.assertEqual((result.scope_files, result.covered_by_bridge), (1, 1))

    def test_new_file_in_scope_fails_until_exempt(self):
        self.touch("src/php/b.rs")
        result = registry.coverage(registry.load(self.root), self.root)
        self.assertEqual(result.uncovered, ["src/php/b.rs"])
        self.append('\n[[exempt]]\npath = "src/php/b.rs"\nreason = "module declarations"\n')
        self.assertTrue(registry.coverage(registry.load(self.root), self.root).ok)

    def test_directory_path_covers_its_files(self):
        self.touch("src/php/sub/c.rs")
        self.append('\n[[bridge]]\nid = "dir"\npaths = ["src/php/sub/"]\nreplaces = "r"\ngap = "g"\n'
                    'docs_checked = ["docs/a.md"]\ndelete_when = "d"\n')
        self.assertTrue(registry.coverage(registry.load(self.root), self.root).ok)

    def test_missing_path_stale_exempt_and_reasonless_exempt_fail(self):
        self.append('\n[[exempt]]\npath = "src/php/a.rs"\nreason = "r"\n'
                    '\n[[exempt]]\npath = "src/php/gone.rs"\nreason = "r"\n')
        self.touch("src/php/n.rs")
        self.append('\n[[exempt]]\npath = "src/php/n.rs"\n')
        result = registry.coverage(registry.load(self.root), self.root)
        self.assertEqual(result.stale_exempt, ["src/php/a.rs"])
        self.assertIn(("exempt", "src/php/gone.rs"), result.missing_paths)
        self.assertEqual(result.exempt_without_reason, ["src/php/n.rs"])
        self.assertFalse(result.ok)

    def test_audit_module_must_exist_and_be_covered(self):
        os.remove(os.path.join(self.root, "src", "php", "a.rs"))
        result = registry.coverage(registry.load(self.root), self.root)
        self.assertIn(("audit", "src/php/a.rs"), result.missing_paths)
        self.assertIn(("a", "src/php/a.rs"), result.missing_paths)

    def test_no_scope_fails(self):
        root = helpers.make_repo(bridges=helpers.BRIDGES.format(framework="0.1.3").replace('scope = ["src/php/"]\n', ""))
        self.addCleanup(shutil.rmtree, root)
        self.assertFalse(registry.coverage(registry.load(root), root).ok)

    def test_this_repository_is_covered(self):
        result = registry.coverage(registry.load(helpers.REPO_ROOT), helpers.REPO_ROOT)
        self.assertTrue(result.ok, result)


if __name__ == "__main__":
    unittest.main()
