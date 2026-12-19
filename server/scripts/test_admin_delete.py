#!/usr/bin/env python3
"""admin-delete.py's own parts: the TOTP code against RFC 6238's SHA-1 vectors, the base32 secret
as src/totp.rs reads it, and what it takes from the login's answer and the dashboard's page.
cargo test runs it (tests/deploy_files.rs) when python3 is present:

    python3 -B scripts/test_admin_delete.py
"""

import importlib.util
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location("admin_delete", os.path.join(HERE, "admin-delete.py"))
admin_delete = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(admin_delete)

# RFC 6238, appendix B: the SHA-1 seed (20 ASCII bytes) and the eight-digit codes at each time, of
# which a six-digit TOTP is the last six.
SEED = b"12345678901234567890"
VECTORS = [
    (59, "94287082"),
    (1111111109, "07081804"),
    (1111111111, "14050471"),
    (1234567890, "89005924"),
    (2000000000, "69279037"),
    (20000000000, "65353130"),
]


class Totp(unittest.TestCase):
    def test_the_rfc_6238_sha1_vectors_hold(self):
        for at, eight in VECTORS:
            self.assertEqual(admin_delete.totp(SEED, at), eight[-6:], at)

    def test_a_code_holds_for_its_30_second_step(self):
        # 1111111080 to 1111111109 is one step; 1111111110 starts the next.
        self.assertEqual(admin_delete.totp(SEED, 1111111080), admin_delete.totp(SEED, 1111111109))
        self.assertNotEqual(admin_delete.totp(SEED, 1111111110), admin_delete.totp(SEED, 1111111109))


class Base32(unittest.TestCase):
    def test_the_secret_reads_as_the_server_writes_it(self):
        text = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ\n"
        self.assertEqual(admin_delete.base32_decode(text), SEED)
        self.assertEqual(admin_delete.base32_decode(text.lower()), SEED)
        self.assertEqual(admin_delete.base32_decode("GEZD GNBV GY3T QOJQ GEZD GNBV GY3T QOJQ"), SEED)

    def test_anything_else_is_refused(self):
        for text in ["", "\n", "GEZD1GNBV", "GEZD-GNBV"]:
            with self.assertRaises(ValueError, msg=repr(text)):
                admin_delete.base32_decode(text)


class Answers(unittest.TestCase):
    TOKEN = "ab" * 32

    def test_the_session_cookie_is_taken_from_set_cookie(self):
        cookie = "winer_admin=%s; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=43200" % self.TOKEN
        self.assertEqual(admin_delete.session_token(["other=1; Path=/", cookie]), self.TOKEN)
        self.assertIsNone(admin_delete.session_token(["winer_admin=; Max-Age=0"]))
        self.assertIsNone(admin_delete.session_token(["winer_admin=xyz; Path=/"]))
        self.assertIsNone(admin_delete.session_token([]))

    def test_the_csrf_token_is_taken_from_the_dashboard(self):
        page = '<head>\n    <meta name="csrf-token" content="%s" />\n</head>' % self.TOKEN
        self.assertEqual(admin_delete.csrf_token(page), self.TOKEN)
        self.assertIsNone(admin_delete.csrf_token("<form action=/login>"))

    def test_the_password_goes_to_loopback_or_https_alone(self):
        self.assertTrue(admin_delete.loopback_or_https("http://127.0.0.1:8081"))
        self.assertTrue(admin_delete.loopback_or_https("https://admin.example.com"))
        self.assertFalse(admin_delete.loopback_or_https("http://admin.example.com"))
        self.assertFalse(admin_delete.loopback_or_https("ftp://127.0.0.1"))


if __name__ == "__main__":
    result = unittest.main(exit=False, verbosity=2).result
    sys.exit(0 if result.wasSuccessful() and result.testsRun > 0 else 1)
