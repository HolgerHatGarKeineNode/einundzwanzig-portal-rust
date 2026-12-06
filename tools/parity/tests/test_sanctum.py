"""Unit tests for compat-sanctum: token minting the way the PHP portal minted, the case list, calibration and verdict."""

import itertools
import json
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import sanctum  # noqa: E402


def tokens():
    return sanctum.plan_tokens(first_id=41, user=1, other_user=2, lecturer=5, missing_user=9001)


class Minting(unittest.TestCase):
    def test_crc32b_is_phps_crc32b(self):
        # CRC-32/ISO-HDLC check value; PHP: hash('crc32b', '123456789') === 'cbf43926'
        self.assertEqual(sanctum.crc32b("123456789"), "cbf43926")

    def test_plaintext_is_forty_alphanumerics_plus_their_crc32b(self):
        cycle = itertools.cycle("aB3")
        plain = sanctum.plaintext(rand=lambda _alphabet: next(cycle))
        self.assertEqual(plain, "aB3" * 13 + "a" + sanctum.crc32b("aB3" * 13 + "a"))
        self.assertRegex(sanctum.plaintext(), r"^[A-Za-z0-9]{40}[0-9a-f]{8}$")

    def test_stored_token_is_sha256_hex_of_the_plaintext(self):
        self.assertEqual(sanctum.token_hash("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")

    def test_bearer_is_id_pipe_plaintext_and_ids_are_consecutive(self):
        t = tokens()
        self.assertEqual([x["id"] for x in t.values()], list(range(41, 41 + len(t))))
        for x in t.values():
            self.assertEqual(x["bearer"], f"{x['id']}|{x['plain']}")
            self.assertEqual(x["hash"], sanctum.token_hash(x["plain"]))
        self.assertEqual(len({x["plain"] for x in t.values()}), len(t))

    def test_sql_stores_hash_and_morph_class_never_the_plaintext_and_deletes_the_revoked_one(self):
        t = tokens()
        sql = sanctum.mint_sql(t)
        self.assertIn("'App\\Models\\User'", sql)
        self.assertIn("'App\\Models\\Lecturer'", sql)
        for x in t.values():
            self.assertIn(x["hash"], sql)
            self.assertNotIn(x["plain"], sql)
        self.assertTrue(sql.endswith(f"DELETE FROM personal_access_tokens WHERE id = {t['revoked']['id']};"))
        self.assertIn("interval '-1 day'", sql)
        self.assertIn("interval '+1 day'", sql)


class Cases(unittest.TestCase):
    def setUp(self):
        self.t = tokens()
        self.cases = sanctum.cases(self.t, 1, 2)

    def test_ids_are_unique_and_every_case_states_a_reference_status(self):
        ids = [c[0] for c in self.cases]
        self.assertEqual(len(ids), len(set(ids)))
        self.assertTrue(all(c[2] in (200, 401) for c in self.cases))

    def test_the_contract_cases_are_present(self):
        by_id = {c[0]: c for c in self.cases}
        self.assertEqual(by_id["valid"][1]["Authorization"], f"Bearer {self.t['valid']['bearer']}")
        self.assertEqual(by_id["valid"][1]["Accept"], "application/json")
        self.assertEqual(by_id["valid"][2:], (200, 1))
        self.assertEqual(by_id["valid#other-user"][3], 2)
        for negative in ("wrong-secret", "revoked", "expired", "malformed#empty-secret", "no-authorization"):
            self.assertEqual(by_id[negative][2], 401, negative)
        self.assertNotIn("Authorization", by_id["no-authorization"][1])

    def test_wrong_secret_keeps_the_id_and_changes_only_the_secret(self):
        header = dict((c[0], c[1]) for c in self.cases)["wrong-secret"]["Authorization"]
        token_id, secret = header.removeprefix("Bearer ").split("|")
        self.assertEqual(int(token_id), self.t["valid"]["id"])
        self.assertNotEqual(secret, self.t["valid"]["plain"])
        self.assertRegex(secret, r"^[A-Za-z0-9]{40}[0-9a-f]{8}$")

    def test_requests_use_the_route_list_key_of_api_user(self):
        reqs = sanctum.requests_for(self.cases)
        self.assertTrue(all(r["route"] == "GET|HEAD api/user" and r["target"] == "/api/user" for r in reqs))


def pair(case_id, left_status, left_body=b"{}", expect_status=200, expect_user=None, right_status=None):
    req = {"id": case_id, "expect_status": expect_status, "expect_user": expect_user}
    left = {"status": left_status, "body": left_body}
    right = {"status": right_status or left_status, "body": left_body}
    return (req, case_id, "/api/user", left, right)


class Calibration(unittest.TestCase):
    def test_reference_answering_as_stated_is_no_failure(self):
        pairs = [pair("a", 200, json.dumps({"id": 1}).encode(), 200, 1), pair("b", 401, expect_status=401)]
        self.assertEqual(sanctum.calibration_failures(pairs), [])

    def test_reference_status_other_than_stated_fails_even_when_the_candidate_agrees(self):
        # a broken mint: both sides 401 for the valid token
        failures = sanctum.calibration_failures([pair("valid", 401, expect_status=200, expect_user=1)])
        self.assertEqual(failures, [{"request": "valid", "expected_status": 200, "reference_status": 401}])

    def test_wrong_user_behind_a_200_fails(self):
        failures = sanctum.calibration_failures([pair("valid", 200, json.dumps({"id": 2}).encode(), 200, 1)])
        self.assertEqual(failures, [{"request": "valid", "expected_user": 1, "reference_user": 2}])

    def test_non_json_200_fails_instead_of_raising(self):
        self.assertEqual(len(sanctum.calibration_failures([pair("valid", 200, b"<html>", 200, 1)])), 1)


class DbAndVerdict(unittest.TestCase):
    def test_last_used_stamp_must_match_per_token(self):
        t = tokens()
        left = {t["valid"]["id"]: True, t["expired"]["id"]: False}
        self.assertEqual(sanctum.db_differences(t, left, dict(left)), [])
        right = {**left, t["expired"]["id"]: True}
        self.assertEqual([d["token"] for d in sanctum.db_differences(t, left, right)], ["expired"])

    def report(self, differences=0, stale=0):
        return {"differences": [{}] * differences, "accepted": [], "stale_accepted": [{}] * stale}

    def test_verdict(self):
        ok_pairs = [pair("a", 200)]
        self.assertTrue(sanctum.verdict_line(self.report(), ok_pairs, [], [], 1.0)[0])
        self.assertFalse(sanctum.verdict_line(self.report(differences=1), ok_pairs, [], [], 1.0)[0])
        self.assertFalse(sanctum.verdict_line(self.report(stale=1), ok_pairs, [], [], 1.0)[0])
        self.assertFalse(sanctum.verdict_line(self.report(), ok_pairs, [{"request": "a"}], [], 1.0)[0])
        self.assertFalse(sanctum.verdict_line(self.report(), ok_pairs, [], [{"token": "x"}], 1.0)[0])
        self.assertFalse(sanctum.verdict_line(self.report(), [pair("a", 429)], [], [], 1.0)[0])
        self.assertFalse(sanctum.verdict_line(self.report(), [], [], [], 1.0)[0])
        line = sanctum.verdict_line(self.report(), ok_pairs, [], [], 1.0)[1]
        self.assertTrue(re.match(r"parity: mode=compat-sanctum result=PASS cases=1 differences=0 ", line), line)


if __name__ == "__main__":
    unittest.main()
