"""Unit tests for the write-mode follow-ups: NEW migrate step, NEW queue summary, PARITY_NEW_ROOT, per-side
storage roots, uploads (multipart, temp names, file comparison), random-on-insert names, test keys."""

import hashlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from lib import config as config_mod  # noqa: E402
from lib import dbstate, secp256k1, storage_roots, write, write_scenarios  # noqa: E402
from lib.errors import HarnessError  # noqa: E402


class FakeDb:
    def __init__(self, answers):
        self.answers, self.queries = answers, []

    def rows(self, database, sql):
        self.queries.append(sql)
        for needle, rows in self.answers.items():
            if needle in sql:
                return rows
        return []


class Tmp(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="parity-test-")
        self.addCleanup(shutil.rmtree, self.tmp)


class NewMigrateSide(Tmp):
    def run_side(self, outcome, tables):
        run = write.WriteRun.__new__(write.WriteRun)
        run.config, run.run_dir, run.binary = {}, self.tmp, "/x/new-binary"
        run.db = FakeDb({"information_schema.tables": [[t] for t in tables]})
        with mock.patch.object(write, "migrate_new", return_value=outcome) as m:
            result = run.migrate_new_side("clone_b", 3)
        self.assertEqual(m.call_args.kwargs["log_name"], "w3-new-migrate.log")
        return result

    def test_success_needs_every_queue_table(self):
        self.assertIsNone(self.run_side((0, "log"), sorted(dbstate.NEW_QUEUE_TABLES) + ["users"]))

    def test_missing_queue_table_after_exit_zero_fails(self):
        why = self.run_side((0, "log"), ["users", "queue_jobs", "queue_failed_jobs", "queue_job_batches"])
        self.assertIn("queue_job_batch_jobs", why)

    def test_nonzero_exit_fails_with_log(self):
        why = self.run_side((1, "/r/w3-new-migrate.log"), sorted(dbstate.NEW_QUEUE_TABLES))
        self.assertIn("exited 1", why)
        self.assertIn("/r/w3-new-migrate.log", why)

    def test_binary_not_runnable_fails(self):
        self.assertIn("not runnable", self.run_side(None, sorted(dbstate.NEW_QUEUE_TABLES)))


class QueueSummary(unittest.TestCase):
    def test_new_side_reads_queue_tables_with_display_name_fallback(self):
        db = FakeDb({"from queue_jobs": [["App\\Jobs\\DeliverWebhookJob", "default"]],
                     "from queue_failed_jobs": [["deliver_webhook", "default", "Error"]]})
        out = dbstate.queue_summary(db, "c", "new")
        self.assertEqual(out, {"jobs": [["App\\Jobs\\DeliverWebhookJob", "default"]],
                               "failed_jobs": [["deliver_webhook", "default", "Error"]]})
        self.assertTrue(all("coalesce(payload::json->>'displayName', payload::json->>'job')" in q for q in db.queries))
        self.assertFalse(any(" from jobs " in q for q in db.queries))

    def test_old_side_reads_laravel_tables(self):
        db = FakeDb({})
        dbstate.queue_summary(db, "c", "old")
        self.assertTrue(any("from jobs" in q for q in db.queries))
        self.assertTrue(any("from failed_jobs" in q for q in db.queries))

    def test_queue_tables_excluded_and_extra_tables_reported(self):
        self.assertTrue(dbstate.NEW_QUEUE_TABLES <= dbstate.EXCLUDED)
        catalog = mock.Mock(columns={"users": {}, "meetups": {}})
        db = FakeDb({"information_schema.tables": [["users"], ["meetups"], ["queue_jobs"], ["sessions"], ["new_only"]]})
        self.assertEqual(dbstate.extra_tables(db, "c", catalog), ["new_only"])


class NewRoot(Tmp):
    def test_default_is_this_tree(self):
        self.assertEqual(config_mod.resolve_new_root(""), config_mod.NEW_ROOT)
        self.assertEqual(config_mod.new_root({}), config_mod.NEW_ROOT)

    def test_absolute_path_and_binary_inside_it(self):
        self.assertEqual(config_mod.resolve_new_root(self.tmp), self.tmp)
        self.assertEqual(config_mod.default_new_binary({"PARITY_NEW_ROOT": self.tmp}),
                         os.path.join(self.tmp, "target", "release", "einundzwanzig-portal-rust"))

    def test_missing_directory_is_a_harness_error(self):
        with self.assertRaises(HarnessError):
            config_mod.resolve_new_root(os.path.join(self.tmp, "nope"))


class StorageRoots(Tmp):
    def setUp(self):
        super().setUp()
        self.old = os.path.join(self.tmp, "old")
        os.makedirs(os.path.join(self.old, "storage", "app", "public"))
        self.key_files("oauth-private.key", "oauth-public.key")
        self.new = os.path.join(self.tmp, "new")
        for d in ("storage/app/public", "public", "resources"):
            os.makedirs(os.path.join(self.new, d))
        self.config = {"PARITY_OLD_ROOT": self.old, "PARITY_NEW_ROOT": self.new}
        self.run_dir = os.path.join(self.tmp, "run")

    def key_files(self, *entries):
        storage = os.path.join(self.old, "storage")
        for entry in storage_roots.OLD_LINKED:
            if os.path.lexists(os.path.join(storage, entry)):
                os.remove(os.path.join(storage, entry))
        for entry in entries:
            with open(os.path.join(storage, entry), "w") as fh:
                fh.write("k")

    def test_old_side_gets_own_tree_and_linked_passport_keys(self):
        root, env = storage_roots.old_storage(self.run_dir, "w0a", self.config)
        self.assertEqual(env, {"LARAVEL_STORAGE_PATH": root})
        self.assertTrue(root.startswith(self.run_dir))
        for d in storage_roots.STORAGE_DIRS:
            self.assertTrue(os.path.isdir(os.path.join(root, d)), d)
        for entry in storage_roots.OLD_LINKED:
            self.assertEqual(os.readlink(os.path.join(root, entry)), os.path.join(self.old, "storage", entry))

    def test_both_keys_present_uses_old_storage(self):
        self.assertEqual(storage_roots.passport_key_source(self.config), "old")
        self.assertEqual(storage_roots.passport_key_dir(self.run_dir, self.config), os.path.join(self.old, "storage"))
        self.assertFalse(os.path.exists(os.path.join(self.run_dir, "passport-keys")))

    def test_no_key_generates_a_private_pair_for_the_run(self):
        self.key_files()
        self.assertEqual(storage_roots.passport_key_source(self.config), "none")
        root, _ = storage_roots.old_storage(self.run_dir, "w0a", self.config)
        generated = os.path.join(self.run_dir, "passport-keys")
        for entry in storage_roots.OLD_LINKED:
            self.assertEqual(os.readlink(os.path.join(root, entry)), os.path.join(generated, entry))
            self.assertEqual(os.stat(os.path.join(generated, entry)).st_mode & 0o777, 0o600)
        with open(os.path.join(generated, "oauth-private.key")) as fh:
            self.assertIn("BEGIN PRIVATE KEY", fh.read())
        with open(os.path.join(generated, "oauth-public.key")) as fh:
            self.assertIn("BEGIN PUBLIC KEY", fh.read())

    def test_half_pair_fails_closed(self):
        for present in storage_roots.OLD_LINKED:
            with self.subTest(present=present):
                self.key_files(present)
                with self.assertRaisesRegex(HarnessError, f"holds only {present}"):
                    storage_roots.old_storage(self.run_dir, "w0a", self.config)
                self.assertFalse(os.path.exists(os.path.join(self.run_dir, "passport-keys")))

    def test_dangling_key_link_fails_closed(self):
        self.key_files("oauth-private.key")
        os.symlink(os.path.join(self.tmp, "gone.key"), os.path.join(self.old, "storage", "oauth-public.key"))
        with self.assertRaisesRegex(HarnessError, "dangles.*oauth-public.key"):
            storage_roots.passport_key_dir(self.run_dir, self.config)
        self.assertFalse(os.path.exists(os.path.join(self.run_dir, "passport-keys")))

    def test_new_base_links_everything_but_storage(self):
        base, root, env = storage_roots.new_base(self.run_dir, "w0b", self.config)
        self.assertEqual(env["APP_BASE_PATH"], base)
        self.assertEqual(root, os.path.join(base, "storage"))
        self.assertFalse(os.path.islink(root))
        self.assertTrue(os.path.islink(os.path.join(base, "public")))
        with open(os.path.join(root, "app", "public", "x"), "w") as fh:
            fh.write("upload")
        self.assertEqual(os.listdir(os.path.join(self.new, "storage", "app", "public")), [])

    def test_guard_fails_when_a_real_public_disk_changes(self):
        before = storage_roots.snapshot(storage_roots.public_disks(self.config))
        storage_roots.untouched_guard(before)
        os.makedirs(os.path.join(self.old, "storage", "app", "public", "2068"))
        with self.assertRaises(HarnessError):
            storage_roots.untouched_guard(before)

    def test_php_prepend_only_copies_the_storage_variable(self):
        path = storage_roots.php_prepend(self.tmp)
        with open(os.path.join(self.tmp, "98-parity-storage.ini")) as fh:
            self.assertEqual(fh.read(), f"auto_prepend_file={path}\n")
        with open(path) as fh:
            src = fh.read()
        self.assertEqual(src.count("LARAVEL_STORAGE_PATH"), 3)
        self.assertNotIn("getenv()", src)


class Uploads(Tmp):
    def test_multipart_body_carries_fields_and_file(self):
        body, ctype = write.multipart({"a": "1"}, {"file": ("logo.png", b"\x89PNG..", "image/png")})
        self.assertEqual(ctype, f"multipart/form-data; boundary={write.MULTIPART_BOUNDARY}")
        self.assertIn(b'name="a"\r\n\r\n1\r\n', body)
        self.assertIn(b'name="file"; filename="logo.png"\r\nContent-Type: image/png\r\n\r\n\x89PNG..\r\n', body)
        self.assertTrue(body.endswith(f"--{write.MULTIPART_BOUNDARY}--\r\n".encode()))

    def test_upload_fixtures_are_deterministic_images(self):
        a, b = write.upload_fixtures(), write.upload_fixtures()
        self.assertEqual(a, b)
        self.assertEqual(a["logo.png"][1][:4], b"\x89PNG")
        self.assertEqual(a["avatar.jpg"][1][:2], b"\xff\xd8")

    def test_temp_names_normalized_only_in_upload_steps(self):
        body = b'{"logo":"http://portal.test/storage/2068/php613agmg84qph59J74Mp","t":"/2068/conversions/php613agmg84qph59J74Mp-preview.jpg"}'
        cap = {"body": body}
        self.assertEqual(write._upload_names(cap, {"files": {"file": "logo.png"}})["body"],
                         b'{"logo":"http://portal.test/storage/2068/<upload>","t":"/2068/conversions/<upload>-preview.jpg"}')
        self.assertIs(write._upload_names(cap, {}), cap)
        self.assertEqual(write.UPLOAD_TEMP_NAME.sub(b"<upload>", b"phpinfo php12345"), b"phpinfo php12345")

    def _side(self, name, files):
        root = os.path.join(self.tmp, name)
        for rel, data in files.items():
            path = os.path.join(root, "app", "public", rel)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as fh:
                fh.write(data)
        return root

    def _png(self, shade):
        from PIL import Image

        buf = io.BytesIO()
        Image.new("RGB", (40, 40), (shade, 80, 80)).save(buf, "PNG")
        return buf.getvalue()

    def test_files_paired_through_media_id_map_and_temp_names(self):
        roots = {"left": self._side("l", {"7/phpAAAAAAAAA": b"orig", "7/conversions/phpAAAAAAAAA-thumb.jpg": self._png(80)}),
                 "right": self._side("r", {"9/phpBBBBBBBBB": b"orig", "9/conversions/phpBBBBBBBBB-thumb.jpg": self._png(81)})}
        self.assertEqual(write.file_differences(roots, {"media": {json.dumps([9]): json.dumps([7])}}), [])
        self.assertEqual(write.file_differences(roots, {})[0]["kind"], "paths")

    def test_original_compared_by_hash_and_conversion_by_image_tolerance(self):
        roots = {"left": self._side("l", {"7/phpAAAAAAAAA": b"orig", "7/conversions/phpAAAAAAAAA-thumb.jpg": self._png(80)}),
                 "right": self._side("r", {"7/phpBBBBBBBBB": b"origX", "7/conversions/phpBBBBBBBBB-thumb.jpg": self._png(200)})}
        kinds = sorted(d["kind"] for d in write.file_differences(roots, {}))
        self.assertEqual(kinds, ["image", "sha256"])

    def test_files_calibration(self):
        scenario = {"expect": {"files": "min:2"}, "steps": [], "tables": []}
        facts = {"touched": {"left": []}, "inserted": {}}
        effects = {"left": {"broadcasts": [], "webhooks": []}, "left_views": {"webhooks": []}, "unattributed": 0}
        self.assertTrue(any("files" in f for f in write.calibration(scenario, {}, facts, effects, {"jobs": [], "failed_jobs": []}, 1)))
        self.assertFalse(any("files" in f for f in write.calibration(scenario, {}, facts, effects, {"jobs": [], "failed_jobs": []}, 3)))


class RandomOnInsert(unittest.TestCase):
    def normalizer(self):
        catalog = mock.Mock(columns={"users": {"name": "character varying"}, "media": {"file_name": "character varying"}})
        return dbstate.Normalizer(catalog, "users", (0.0, 1.0)), dbstate.Normalizer(catalog, "media", (0.0, 1.0))

    def test_generated_name_only_on_inserted_rows(self):
        users, _ = self.normalizer()
        self.assertEqual(users.row({"name": "aB3dE5gH9k"})["name"], "<random:name>")
        self.assertEqual(users.row({"name": "aB3dE5gH9k"}, {"name": "Xx3dE5gH9k"})["name"], "aB3dE5gH9k")
        self.assertEqual(users.row({"name": "Satoshi N."})["name"], "Satoshi N.")

    def test_media_file_name_temp_shape(self):
        _, media = self.normalizer()
        self.assertEqual(media.row({"file_name": "php613agmg84qph59J74Mp"})["file_name"], "<random:file_name>")
        self.assertEqual(media.row({"file_name": "logo.png"})["file_name"], "logo.png")


class TestKeys(unittest.TestCase):
    def test_bip340_vector_0(self):
        self.assertEqual(secp256k1.xonly_pubkey(3).upper(),
                         "F9308A019258C31049344F85F89D5229B531C845836F99B08601F113BCE036F9")
        self.assertEqual(secp256k1.schnorr_sign(3, bytes(32)).upper(),
                         "E907831F80848D1069A5371B402410364BDF1C5F8307B0084C55F1CE2DCA8215"
                         "25F66A4A85EA8B71E482A74F382D2CE5EBEEE8FDB2172F477DF4900D310536C0")

    def test_ecdsa_signature_verifies_and_is_low_s(self):
        secret, digest = secp256k1.secret_from_label("lnurl"), hashlib.sha256(b"k1").digest()
        sig = secp256k1.ecdsa_sign_der(secret, digest)
        self.assertTrue(secp256k1.ecdsa_verify_der(secp256k1.compressed_pubkey(secret), digest, sig))
        self.assertFalse(secp256k1.ecdsa_verify_der(secp256k1.compressed_pubkey(secret), hashlib.sha256(b"x").digest(), sig))
        self.assertEqual(sig, secp256k1.ecdsa_sign_der(secret, digest))
        for i in range(16):  # about half of the raw s values are high; every emitted one must be low
            der = bytes.fromhex(secp256k1.ecdsa_sign_der(secret, hashlib.sha256(bytes([i])).digest()))
            s_value = int.from_bytes(der[6 + der[3]:], "big")
            self.assertLessEqual(s_value, secp256k1.N // 2)

    def test_npub_bech32_known_vector(self):
        # NIP-19 example: hex 3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d
        data = bytes.fromhex("3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d")
        self.assertEqual(secp256k1.bech32_encode("npub", data),
                         "npub180cvv07tjdrrgpa0j7j7tmnyl2yr6yr7l8j4s3evf6u64th6gkwsyjh6w6")

    def test_vectors_verified_by_old_php_libraries(self):
        # Verified on 2026-12-02 against OLD's vendor code: eza\lnurl\auth() (Elliptic\EC secp256k1 verify,
        # 'hex') returned '1' for this signature and '' for one over another digest; swentel nostr-php
        # Event::verify() returned true (false with content changed); Key::convertPublicKeyToBech32() gave the npub.
        secret = secp256k1.secret_from_label("owner")
        self.assertEqual(secp256k1.ecdsa_sign_der(secret, bytes(range(32))),
                         "3045022100fda459ae28b8954019778266a69c1fabd086340ea0c44e2d318814e7a627648e02201bf535137863bdde19"
                         "81cccbefdf215925c123a7bcb6c1376f48570915383f37")
        ev = secp256k1.nostr_event(secret, 22242, [["challenge", "c0ffee"]], "", 1800000000)
        self.assertEqual(ev["sig"], "2113a6fb77521ef97407f8b4970fb4be29b319269fa21770bb5df0b2c8cb97fe72fd58813fc0ad7db849645741"
                                    "010d8606596899913cf86d972a650cf11a2495")
        self.assertEqual(secp256k1.npub(secret), "npub19tvwcl3ep93dfdh3eqrgl58rvxhn7j03twrazezfgprwfk76q7nssggyzj")

    def test_nostr_event_id_is_nip01_hash(self):
        ev = secp256k1.nostr_event(secp256k1.secret_from_label("owner"), 22242, [["challenge", "abc"]], "", 1_800_000_000)
        serialized = json.dumps([0, ev["pubkey"], ev["created_at"], 22242, [["challenge", "abc"]], ""], separators=(",", ":"))
        self.assertEqual(ev["id"], hashlib.sha256(serialized.encode()).hexdigest())
        self.assertEqual(len(ev["sig"]), 128)


class FollowupScenarios(unittest.TestCase):
    CTX = {"meetup": 2, "owner": 1, "meetup_slug": "m", "stranger": 4, "revoker": 5, "candidate": 6, "event": 3,
           "closed_event": None, "country": 1, "city": 1, "lecturer": 1, "course": 1, "subscription": None,
           "first_token_id": 1}

    def test_upload_steps_name_existing_fixtures(self):
        names = set(write.upload_fixtures())
        for s in write_scenarios.upload_scenarios(self.CTX):
            for step in s["steps"]:
                self.assertTrue(set(step.get("files", {}).values()) <= names, step)

    def test_leader_candidates_get_test_npubs_in_fixture(self):
        sql = write_scenarios.fixture_sql(self.CTX, {}, "https://x", "e")
        for name in [n for n in write_scenarios.NOSTR_USERS if n in self.CTX]:
            self.assertIn(f"UPDATE users SET nostr = '{write_scenarios.test_npub(name)}' WHERE id = {self.CTX[name]};", sql)
        self.assertNotIn(write_scenarios.test_npub(write_scenarios.FRESH_NOSTR_LABEL), sql)
        self.assertNotIn(write_scenarios.test_npub("board"), sql)  # not in this context: skipped, not "None"
        self.assertNotIn("WHERE id = None", sql)


if __name__ == "__main__":
    unittest.main()
