"""Unit tests for --schema: catalog snapshot, diff, exclusions and the planted-mutation planner."""

import copy
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import schema  # noqa: E402
from lib.errors import HarnessError  # noqa: E402

PARITY_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def col(table, name, num, typ="bigint", notnull=False, default=None):
    return ["public", table, name, num, typ, notnull, default, "", "", None]


def rows():
    """A two-table schema in the shape QUERIES returns it."""
    return {
        "tables": [["public", "users", "r", "p", False], ["public", "posts", "r", "p", False],
                   ["public", "migrations", "r", "p", False]],
        "columns": [col("users", "id", 1, notnull=True, default="nextval('users_id_seq'::regclass)"),
                    col("users", "name", 2, "character varying(255)", notnull=True),
                    col("users", "bio", 3, "text"),
                    col("users", "score", 4, "integer"),
                    col("posts", "id", 1, notnull=True, default="nextval('posts_id_seq'::regclass)"),
                    col("posts", "user_id", 2, notnull=True),
                    col("posts", "title", 3, "character varying(255)"),
                    col("migrations", "id", 1, "integer", notnull=True)],
        "indexes": [["public", "users", "users_pkey", "CREATE UNIQUE INDEX users_pkey ON public.users USING btree (id)"],
                    ["public", "posts", "posts_pkey", "CREATE UNIQUE INDEX posts_pkey ON public.posts USING btree (id)"],
                    ["public", "posts", "posts_user_id_index", "CREATE INDEX posts_user_id_index ON public.posts USING btree (user_id)"]],
        "constraints": [["public", "users", "users_pkey", "p", "PRIMARY KEY (id)", "id"],
                        ["public", "users", "users_id_not_null", "n", "NOT NULL id", "id"],
                        ["public", "users", "users_name_not_null", "n", "NOT NULL name", "name"],
                        ["public", "posts", "posts_pkey", "p", "PRIMARY KEY (id)", "id"],
                        ["public", "posts", "posts_id_not_null", "n", "NOT NULL id", "id"],
                        ["public", "posts", "posts_user_id_not_null", "n", "NOT NULL user_id", "user_id"],
                        ["public", "posts", "posts_user_id_foreign", "f",
                         "FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE", "user_id"],
                        ["public", "migrations", "migrations_id_not_null", "n", "NOT NULL id", "id"]],
        "sequences": [["public", "users_id_seq", "bigint", 1, 1, 1, 9223372036854775807, 1, False, "public.users.id"],
                      ["public", "posts_id_seq", "bigint", 1, 1, 1, 9223372036854775807, 1, False, "public.posts.id"],
                      ["public", "orphan_seq", "bigint", 1, 1, 1, 9223372036854775807, 1, False, None]],
        "views": [], "functions": [], "triggers": [], "types": [],
        "extensions": [["plpgsql", "1.0"]],
    }


def snap(mutate=None):
    data = copy.deepcopy(rows())
    if mutate:
        mutate(data)
    return schema.build_snapshot(data)


def find(data, key, name):
    return next(r for r in data[key] if name in r)


def diff(mutate, excluded=frozenset()):
    return schema.diff_snapshots(snap(), snap(mutate), excluded)[0]


def ids(differences):
    return sorted(schema.identity(d) for d in differences)


class Diff(unittest.TestCase):
    def test_identical_schemas_have_no_difference(self):
        self.assertEqual(schema.diff_snapshots(snap(), snap()), ([], 0))

    def test_dropped_column_is_one_difference_without_column_order_noise(self):
        def drop(d):
            d["columns"].remove(find(d, "columns", "name"))
            d["constraints"].remove(find(d, "constraints", "users_name_not_null"))
        self.assertEqual(ids(diff(drop)), [("column", "users.name", "missing-on-right", None),
                                           ("constraint", "users.<not-null:name>", "missing-on-right", None)])

    def test_type_nullability_and_default_changes_name_the_property(self):
        def change(d):
            find(d, "columns", "title")[4] = "text"
            find(d, "columns", "bio")[5] = True
            find(d, "columns", "score")[6] = "0"
        self.assertEqual(ids(diff(change)), [("column", "posts.title", "changed", "type"),
                                             ("column", "users.bio", "changed", "not_null"),
                                             ("column", "users.score", "changed", "default")])

    def test_index_definition_change_is_reported(self):
        def change(d):
            find(d, "indexes", "posts_user_id_index")[3] = "CREATE INDEX posts_user_id_index ON public.posts USING hash (user_id)"
        self.assertEqual(ids(diff(change)), [("index", "posts.posts_user_id_index", "changed", "definition")])

    def test_fk_action_change_is_reported(self):
        def change(d):
            find(d, "constraints", "posts_user_id_foreign")[4] = "FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE SET NULL"
        self.assertEqual(ids(diff(change)), [("constraint", "posts.posts_user_id_foreign", "changed", "definition")])

    def test_sequence_property_and_orphan_sequence_are_reported(self):
        def change(d):
            find(d, "sequences", "users_id_seq")[4] = 2
            d["sequences"].remove(find(d, "sequences", "orphan_seq"))
        self.assertEqual(ids(diff(change)), [("sequence", "orphan_seq", "missing-on-right", None),
                                             ("sequence", "users_id_seq", "changed", "increment")])

    def test_swapped_column_order_is_one_difference(self):
        def swap(d):
            find(d, "columns", "bio")[3], find(d, "columns", "score")[3] = 4, 3
        self.assertEqual(ids(diff(swap)), [("column-order", "users", "changed", "order")])

    def test_missing_table_is_reported_once_with_its_children_counted(self):
        def drop(d):
            for key in ("tables", "columns", "indexes", "constraints", "sequences"):
                d[key] = [r for r in d[key] if "posts" not in r and "public.posts.id" not in r]
        differences = diff(drop)
        self.assertEqual(ids(differences), [("table", "posts", "missing-on-right", None)])
        # 3 columns + column order + 2 indexes + 4 constraints + 1 owned sequence
        self.assertEqual(differences[0]["children"], 11)

    def test_extra_table_on_new_is_reported(self):
        def add(d):
            d["tables"].append(["public", "extra", "r", "p", False])
            d["columns"].append(col("extra", "id", 1))
        self.assertEqual(ids(diff(add)), [("table", "extra", "missing-on-left", None)])


class NotNullNormalization(unittest.TestCase):
    def test_auto_generated_names_compare_equal_even_when_they_differ(self):
        def rename(d):
            find(d, "constraints", "users_name_not_null")[2] = "legacy_users_name_not_null"
        self.assertEqual(diff(rename), [])

    def test_auto_name_with_collision_suffix_is_still_auto(self):
        def rename(d):
            find(d, "constraints", "users_name_not_null")[2] = "users_name_not_null1"
        self.assertEqual(diff(rename), [])

    def test_a_hand_chosen_name_still_compares(self):
        def rename(d):
            find(d, "constraints", "users_name_not_null")[2] = "name_required"
        self.assertEqual(ids(diff(rename)), [("constraint", "users.<not-null:name>", "changed", "name")])

    def test_other_constraint_names_are_not_normalized(self):
        def rename(d):
            find(d, "constraints", "posts_user_id_foreign")[2] = "posts_user_not_null"
        self.assertEqual(ids(diff(rename)), [("constraint", "posts.posts_user_id_foreign", "missing-on-right", None),
                                             ("constraint", "posts.posts_user_not_null", "missing-on-left", None)])


class Exclusions(unittest.TestCase):
    def resolve(self, entries, right_mutate=None):
        left, right = snap(), snap(right_mutate)
        excluded, rows_, problems = schema.resolve_exclusions(left, right, entries)
        differences, skipped = schema.diff_snapshots(left, right, excluded)
        return problems + differences, skipped, rows_

    def test_both_excludes_the_table_and_its_children_on_either_side(self):
        def change(d):
            find(d, "columns", "migrations")[4] = "bigint"
            d["columns"].append(col("migrations", "batch", 2, "integer"))
        differences, skipped, rows_ = self.resolve([{"table": "migrations", "applies": "both", "reason": "r"}], change)
        self.assertEqual(differences, [])
        self.assertGreater(skipped, 0)
        self.assertEqual(rows_[0]["present_on"], ["left", "right"])

    def test_without_the_entry_the_same_change_is_reported(self):
        def change(d):
            find(d, "columns", "migrations")[4] = "bigint"
        differences, _, _ = self.resolve([], change)
        self.assertEqual(ids(differences), [("column", "migrations.id", "changed", "type")])

    def test_new_only_hides_a_table_only_new_has(self):
        def add(d):
            d["tables"].append(["public", "job_batch_jobs", "r", "p", False])
            d["columns"].append(col("job_batch_jobs", "batch_id", 1, "character varying(36)"))
        differences, skipped, rows_ = self.resolve([{"table": "job_batch_jobs", "applies": "new-only", "reason": "r"}], add)
        self.assertEqual(differences, [])
        self.assertEqual(rows_[0]["present_on"], ["right"])

    def test_new_only_entry_naming_an_old_table_is_a_difference_not_an_exclusion(self):
        def change(d):
            find(d, "columns", "title")[4] = "text"
        differences, _, _ = self.resolve([{"table": "posts", "applies": "new-only", "reason": "r"}], change)
        self.assertEqual(ids(differences), [("column", "posts.title", "changed", "type"),
                                            ("exclusion", "posts", "collides-with-old", None)])

    def test_entry_matching_nothing_is_listed_as_unexercised(self):
        _, _, rows_ = self.resolve([{"table": "rs_sessions", "applies": "new-only", "reason": "r"}])
        self.assertEqual(rows_[0]["present_on"], [])

    def test_shipped_exclusions_load_and_each_has_a_reason(self):
        entries = schema.load_exclusions(os.path.join(PARITY_DIR, "schema-exclusions.json"))
        self.assertIn({"migrations": "both"}, [{e["table"]: e["applies"]} for e in entries])
        self.assertTrue(all(len(e["reason"]) > 20 for e in entries))

    def test_malformed_entry_is_rejected(self):
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as fh:
            fh.write('{"entries": [{"table": "x", "applies": "sometimes", "reason": "r"}]}')
        self.addCleanup(os.unlink, fh.name)
        with self.assertRaises(HarnessError):
            schema.load_exclusions(fh.name)


class MutationPlan(unittest.TestCase):
    def setUp(self):
        data = rows()
        # enough candidates for every mutation kind
        data["columns"] += [col("posts", "body", 4, "character varying(255)"), col("posts", "views", 5, "integer"),
                            col("posts", "slug", 6, "character varying(255)", notnull=True)]
        data["constraints"].append(["public", "posts", "posts_slug_not_null", "n", "NOT NULL slug", "slug"])
        self.snap = schema.build_snapshot(data)
        self.plan = schema.plan_mutations(self.snap, {"migrations"})

    def test_at_least_four_kinds_each_with_an_expected_difference(self):
        kinds = {m["kind"] for m in self.plan if m["expect"]}
        self.assertTrue({"drop-column", "change-type", "drop-index", "fk-action"} <= kinds)

    def test_targets_avoid_excluded_tables_and_columns_an_index_or_constraint_uses(self):
        targets = [e[1] for m in self.plan for e in m["expect"]]
        self.assertFalse(any(t.startswith("migrations") for t in targets))
        drop = next(m for m in self.plan if m["kind"] == "drop-column")["expect"][0][1]
        self.assertNotIn(drop, ("posts.user_id", "users.id", "posts.id"))

    def test_index_target_backs_no_constraint(self):
        idx = next(m for m in self.plan if m["kind"] == "drop-index")["expect"][0][1]
        self.assertEqual(idx, "posts.posts_user_id_index")

    def test_fk_action_flips_cascade_to_restrict(self):
        fk = next(m for m in self.plan if m["kind"] == "fk-action")
        self.assertIn("ON DELETE RESTRICT", fk["sql"])
        self.assertNotIn("CASCADE", fk["sql"])

    def test_normalizer_negative_control_expects_silence(self):
        silent = [m for m in self.plan if not m["expect"]]
        self.assertEqual(len(silent), 1)
        self.assertIn("RENAME CONSTRAINT", silent[0]["sql"])

    def test_plan_is_deterministic(self):
        self.assertEqual(self.plan, schema.plan_mutations(self.snap, {"migrations"}))

    def test_no_candidate_is_an_error_not_a_smaller_probe(self):
        data = rows()
        data["indexes"] = [r for r in data["indexes"] if "posts_user_id_index" not in r]
        with self.assertRaises(HarnessError):
            schema.plan_mutations(schema.build_snapshot(data), {"migrations"})


class Summary(unittest.TestCase):
    def test_classes_summary_counts_by_class_kind_and_property(self):
        differences = [{"class": "column", "kind": "changed", "property": "type"},
                       {"class": "column", "kind": "changed", "property": "type"},
                       {"class": "table", "kind": "missing-on-left", "property": None}]
        self.assertEqual(schema.classes_summary(differences), {"column:changed:type": 2, "table:missing-on-left": 1})


if __name__ == "__main__":
    unittest.main()
