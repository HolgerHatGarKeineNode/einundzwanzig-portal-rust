"""Unit tests for the DB-state diff: deltas, pairing, id maps and the write normalizers."""

import json
import os
import sys
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import dbstate  # noqa: E402

T0, T1 = 1_800_000_000.0, 1_800_000_010.0  # 2027-01-15T08:00:00Z .. +10 s
IN_WINDOW, OUT_OF_WINDOW = "2027-01-15T08:00:05", "2027-01-14T08:00:05"


class FakeCatalog:
    columns = {"events": {"id": "bigint", "meetup_id": "bigint", "title": "character varying",
                          "updated_at": "timestamp without time zone", "group": "uuid", "attendees": "json"},
               "meetups": {"id": "bigint", "name": "text"},
               "api_changes": {"id": "bigint", "resource": "character varying", "resource_id": "bigint"},
               "pivot": {"meetup_id": "bigint", "user_id": "bigint"},
               "personal_access_tokens": {"id": "bigint", "token": "character varying"}}
    primary_keys = {"events": ["id"], "meetups": ["id"], "api_changes": ["id"], "personal_access_tokens": ["id"]}
    foreign_keys = {("events", "meetup_id"): "meetups", ("pivot", "meetup_id"): "meetups"}


def k(i):
    return json.dumps([i])


class World:
    """Three in-memory databases (ref, left, right) behind table_hashes/row_hashes/fetch_rows."""

    def __init__(self, ref):
        self.data = {name: {t: {key: dict(row) for key, row in rows.items()} for t, rows in ref.items()}
                     for name in ("ref", "left", "right")}

    def patch(self):
        def table_hashes(_db, database, catalog):
            return {t: json.dumps(sorted(json.dumps(r, sort_keys=True) for r in rows.values()))
                    for t, rows in self.data[database].items()}

        def row_hashes(_db, database, catalog, table):
            rows = self.data[database].get(table, {})
            if table in catalog.primary_keys:
                return {key: json.dumps(r, sort_keys=True) for key, r in rows.items()}
            out = {}
            for r in rows.values():
                h = "#" + json.dumps(r, sort_keys=True)
                out[h] = out.get(h, 0) + 1
            return out

        def fetch_rows(_db, database, catalog, table, keys):
            rows = self.data[database].get(table, {})
            if table in catalog.primary_keys:
                return {key: rows[key] for key in keys if key in rows}
            return {key: json.loads(key[1:]) for key in keys}

        return mock.patch.multiple(dbstate, table_hashes=table_hashes, row_hashes=row_hashes, fetch_rows=fetch_rows)

    def compare(self):
        with self.patch():
            before = dbstate.table_hashes(None, "ref", FakeCatalog)
            return dbstate.compare_state(None, FakeCatalog, {"ref": "ref", "left": "left", "right": "right"},
                                         {"left": (T0, T1), "right": (T0 + 100, T1 + 100)}, before)


def event(i, title="Meetup", updated=OUT_OF_WINDOW, meetup=1, group=None, attendees=None):
    return {"id": i, "meetup_id": meetup, "title": title, "updated_at": updated, "group": group, "attendees": attendees or []}


def shifted(ts):
    """The same instant in the right side's window (100 s later)."""
    return ts.replace("08:00:05", "08:01:45")


BASE = {"events": {k(1): event(1)}, "meetups": {k(1): {"id": 1, "name": "M1"}}, "api_changes": {}, "pivot": {}}


class CompareState(unittest.TestCase):
    def test_same_writes_on_both_sides_are_equal_after_window_normalization(self):
        w = World(BASE)
        w.data["left"]["events"][k(2)] = event(2, "New", IN_WINDOW, group="11111111-1111-4111-8111-111111111111")
        w.data["right"]["events"][k(2)] = event(2, "New", shifted(IN_WINDOW), group="22222222-2222-4222-8222-222222222222")
        diffs, facts = w.compare()
        self.assertEqual(diffs, [])
        self.assertEqual(facts["inserted"]["events"], [1, 1])
        self.assertEqual(facts["touched"], {"left": ["events"], "right": ["events"]})

    def test_timestamp_outside_the_side_window_stays_strict(self):
        w = World(BASE)
        w.data["left"]["events"][k(2)] = event(2, updated=IN_WINDOW)
        w.data["right"]["events"][k(2)] = event(2, updated=IN_WINDOW)  # inside left's window, not right's
        diffs, _ = w.compare()
        self.assertEqual([(d["kind"], d["column"]) for d in diffs], [("inserted", "updated_at")])

    def test_column_change_on_an_updated_row_is_reported_with_its_key(self):
        w = World(BASE)
        w.data["left"]["events"][k(1)]["title"] = "Renamed"
        w.data["right"]["events"][k(1)]["title"] = "Renamed differently"
        diffs, _ = w.compare()
        self.assertEqual([(d["where"], d["kind"], d["key"], d["column"]) for d in diffs],
                         [("db:events", "updated", k(1), "title")])

    def test_a_json_column_reports_each_differing_field_by_its_path(self):
        w = World(BASE)
        w.data["left"]["events"][k(1)]["attendees"] = {"data": {"location": " Annex ", "id": 1}, "tags": ["a"]}
        w.data["right"]["events"][k(1)]["attendees"] = {"data": {"location": "Annex", "id": 1}, "tags": ["b"]}
        diffs, _ = w.compare()
        self.assertEqual([(d["column"], d["left"], d["right"]) for d in diffs],
                         [("attendees.data.location", " Annex ", "Annex"), ("attendees.tags[0]", "a", "b")])

    def test_a_json_column_that_turns_from_array_to_object_is_one_column_difference(self):
        w = World(BASE)
        w.data["left"]["events"][k(1)]["attendees"] = ["anon_x|Bob"]
        w.data["right"]["events"][k(1)]["attendees"] = {"1": "anon_x|Bob"}
        diffs, _ = w.compare()
        self.assertEqual([(d["column"], d["left"], d["right"]) for d in diffs],
                         [("attendees", ["anon_x|Bob"], {"1": "anon_x|Bob"})])

    def test_update_on_one_side_only_is_a_difference(self):
        w = World(BASE)
        w.data["left"]["events"][k(1)]["updated_at"] = IN_WINDOW
        diffs, _ = w.compare()
        self.assertEqual([(d["kind"], d["column"], d["left"], d["right"]) for d in diffs],
                         [("updated", "updated_at", "<now>", OUT_OF_WINDOW)])

    def test_delete_on_one_side_only_is_a_difference(self):
        w = World(BASE)
        del w.data["right"]["events"][k(1)]
        diffs, _ = w.compare()
        self.assertEqual([(d["kind"], d["key"], d["left"], d["right"]) for d in diffs], [("deleted", k(1), False, True)])

    def test_extra_insert_is_one_count_difference_not_a_cascade(self):
        w = World(BASE)
        for side in ("left", "right"):
            w.data[side]["api_changes"][k(5)] = {"id": 5, "resource": "event", "resource_id": 2}
        w.data["right"]["api_changes"][k(6)] = {"id": 6, "resource": "event", "resource_id": 2}
        diffs, _ = w.compare()
        self.assertEqual([(d["where"], d["kind"], d["left"], d["right"]) for d in diffs],
                         [("db:api_changes", "inserted-count", 1, 2)])

    def test_shifted_id_is_one_id_allocation_difference_and_foreign_keys_follow_the_map(self):
        w = World(BASE)
        w.data["left"]["meetups"][k(2)] = {"id": 2, "name": "New"}
        w.data["left"]["events"][k(3)] = event(3, meetup=2)
        w.data["left"]["api_changes"][k(5)] = {"id": 5, "resource": "meetup", "resource_id": 2}
        w.data["right"]["meetups"][k(7)] = {"id": 7, "name": "New"}
        w.data["right"]["events"][k(3)] = event(3, meetup=7)
        w.data["right"]["api_changes"][k(5)] = {"id": 5, "resource": "meetup", "resource_id": 7}
        diffs, facts = w.compare()
        self.assertEqual([(d["where"], d["kind"], d["left"], d["right"]) for d in diffs],
                         [("db:meetups", "id-allocation", k(2), k(7))])
        self.assertEqual(facts["id_maps"], {"meetups": {k(7): k(2)}})

    def test_pivot_tables_compare_as_multisets(self):
        w = World(BASE)
        w.data["left"]["pivot"]["x"] = {"meetup_id": 1, "user_id": 4}
        w.data["right"]["pivot"]["y"] = {"meetup_id": 1, "user_id": 4}
        diffs, facts = w.compare()
        self.assertEqual(diffs, [])
        self.assertEqual(facts["inserted"]["pivot"], [1, 1])
        w.data["right"]["pivot"]["y"] = {"meetup_id": 1, "user_id": 5}
        diffs, _ = w.compare()
        self.assertEqual([(d["where"], d["kind"]) for d in diffs], [("db:pivot", "inserted-rows")])


class Normalize(unittest.TestCase):
    def norm(self, table="events"):
        return dbstate.Normalizer(FakeCatalog, table, (T0, T1))

    def test_uuid_replaced_only_when_new(self):
        n = self.norm()
        ref = event(1, group="11111111-1111-4111-8111-111111111111")
        self.assertEqual(n.row(dict(ref), ref)["group"], ref["group"])
        changed = {**ref, "group": "33333333-3333-4333-8333-333333333333"}
        self.assertEqual(n.row(changed, ref)["group"], "<uuid>")
        self.assertEqual(n.row(changed)["group"], "<uuid>")

    def test_json_column_now_fields_and_anon_rsvp_key(self):
        n = self.norm()
        row = n.row(event(2, attendees=["anon_" + "a1B2" * 10 + "|Guest", "id_4|Name"]))
        self.assertEqual(row["attendees"], ["anon_<session>|Guest", "id_4|Name"])
        self.assertEqual(n.text("anon_short|x"), "anon_short|x")

    def test_random_column_needs_its_documented_shape(self):
        n = self.norm("personal_access_tokens")
        self.assertEqual(n.row({"id": 1, "token": "a" * 64})["token"], "<random:token>")
        self.assertEqual(n.row({"id": 1, "token": "not-a-hash"})["token"], "not-a-hash")

    def test_window_tolerance_is_one_second(self):
        n = self.norm()
        self.assertTrue(n._in_window("2027-01-15T07:59:59"))
        self.assertFalse(n._in_window("2027-01-15T07:59:58"))
        self.assertTrue(n._in_window("2027-01-15T08:00:11"))
        self.assertFalse(n._in_window("2027-01-15T08:00:12"))


class Delta(unittest.TestCase):
    def test_primary_key_delta(self):
        d = dbstate.SideDelta({"a": "1", "b": "2", "c": "3"}, {"a": "1", "b": "x", "d": "4"})
        self.assertEqual((set(d.inserted), set(d.deleted), d.updated), ({"d"}, {"c"}, {"b"}))

    def test_multiset_delta_counts_duplicates(self):
        d = dbstate.SideDelta({"#r": 1}, {"#r": 3})
        self.assertEqual(d.inserted, {"#r": 2})
        self.assertTrue(d.touched())

    def test_key_order_is_numeric(self):
        self.assertEqual(sorted([k(100), k(12), k(9)], key=dbstate._key_order), [k(9), k(12), k(100)])


if __name__ == "__main__":
    unittest.main()
