#!/usr/bin/env python3
"""Deletes one install id's records through winer-stats's dashboard, as the owner does by hand
(server/README.md: 按安装 ID 删除): the check after a deployment removes its test device this way.
Python 3.6 or later, the standard library alone.

    admin-delete.py --password-file admin.pw --totp-file /etc/winer-stats/admin.totp <install id>

It reads the password from a file (its one line) and the base32 TOTP secret from admin.totp,
computes the current code (RFC 6238: HMAC-SHA1, 30-second steps, six digits), logs in on the admin
listener (POST /login), takes the session cookie, reads the CSRF token from the dashboard (GET /),
deletes the device (POST /api/devices/<id>/delete with x-csrf-token), lists the devices whose id
starts with the same eight digits (GET /api/devices?prefix=...) and logs out. It prints neither
the password, the code, the cookie nor the token.

The server takes a code once: run it again within the same 30 seconds and the login is refused
(and counts as a failure towards the lockout).

Exit status: 0 when the device was deleted and none is listed after; 1 for a refused login, a
deletion not answered 204, or a device still listed; 2 for a wrong argument, an unreadable file
or no answer (refused, timed out, or closed before an answer).
"""

import argparse
import hashlib
import hmac
import http.client
import json
import re
import struct
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ADMIN = "http://127.0.0.1:8081"
COOKIE = "winer_admin"
CSRF_HEADER = "x-csrf-token"
STEP = 30
DIGITS = 6
# RFC 4648's base32 alphabet, as winer-stats writes admin.totp (src/totp.rs).
ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
# An install id as winer makes it (winer_telemetry::valid_id).
INSTALL_ID = re.compile(r"\A[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\Z")
TOKEN = re.compile(r"\A[0-9a-f]{64}\Z")
CSRF_META = re.compile(r'<meta name="csrf-token" content="([0-9a-f]{64})"')


class Failed(Exception):
    """A step that went wrong, with the exit status it ends the script with."""

    def __init__(self, message, status=1):
        Exception.__init__(self, message)
        self.status = status


def base32_decode(text):
    """A base32 secret, spaces, `=` and case ignored, as src/totp.rs reads it."""
    out = bytearray()
    buffer = 0
    bits = 0
    for char in text:
        if char in " =\n\r\t":
            continue
        value = ALPHABET.find(char.upper())
        if value < 0:
            raise ValueError("not base32")
        buffer = ((buffer << 5) | value) & 0xFFFFFFFF
        bits += 5
        if bits >= 8:
            bits -= 8
            out.append((buffer >> bits) & 0xFF)
    if not out:
        raise ValueError("empty")
    return bytes(out)


def code(secret, counter):
    """The six-digit code for step `counter` (RFC 4226's dynamic truncation)."""
    tag = hmac.new(secret, struct.pack(">Q", counter), hashlib.sha1).digest()
    at = tag[-1] & 0x0F
    value = struct.unpack(">I", tag[at : at + 4])[0] & 0x7FFFFFFF
    return "%0*d" % (DIGITS, value % 10 ** DIGITS)


def totp(secret, now):
    """The code for the step `now` (seconds since the epoch) falls in."""
    return code(secret, int(now) // STEP)


def session_token(set_cookies):
    """The session token among the Set-Cookie headers, or None."""
    for header in set_cookies:
        name, _, value = header.split(";", 1)[0].strip().partition("=")
        if name == COOKIE and TOKEN.match(value):
            return value
    return None


def csrf_token(html):
    """The CSRF token in the dashboard's page, or None."""
    found = CSRF_META.search(html)
    return found.group(1) if found else None


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """A redirect is the answer itself: the login's 303 carries the cookie."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def loopback_or_https(url):
    parts = urllib.parse.urlsplit(url)
    if parts.scheme == "https":
        return True
    return parts.scheme == "http" and parts.hostname in ("127.0.0.1", "localhost", "::1")


class Dashboard:
    def __init__(self, base):
        self.base = base.rstrip("/")
        # Direct: no proxy from the environment.
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
        self.cookie = None

    def call(self, method, path, data=None, headers=None):
        """(status, headers, body) of one request; Failed(2) when there is no answer."""
        headers = dict(headers or {})
        if self.cookie:
            headers["Cookie"] = "%s=%s" % (COOKIE, self.cookie)
        request = urllib.request.Request(self.base + path, data=data, headers=headers, method=method)
        try:
            with self.opener.open(request, timeout=30) as response:
                return response.status, response.headers, response.read()
        except urllib.error.HTTPError as error:
            body = error.read()
            error.close()
            return error.code, error.headers, body
        except urllib.error.URLError as error:
            raise Failed("no answer from %s: %s" % (self.base, error.reason), 2)
        except (OSError, http.client.HTTPException) as error:
            # urllib wraps only what fails while sending: a timeout or a closed connection while
            # waiting for the answer, or while reading it, comes as it is.
            raise Failed(
                "no answer from %s: %s: %s" % (self.base, error.__class__.__name__, error), 2
            )

    def login(self, password, secret):
        form = urllib.parse.urlencode({"password": password, "code": totp(secret, time.time())})
        status, headers, _ = self.call(
            "POST",
            "/login",
            form.encode("utf-8"),
            {"Content-Type": "application/x-www-form-urlencoded"},
        )
        if status == 401:
            raise Failed("login refused: the password or the code is wrong (or the code was used)")
        if status == 429:
            raise Failed("login refused: locked after five failures, or another login was being checked")
        if status != 303:
            raise Failed("login answered %d" % status)
        self.cookie = session_token(headers.get_all("Set-Cookie") or [])
        if self.cookie is None:
            raise Failed("the login set no session cookie")

    def csrf(self):
        status, _, body = self.call("GET", "/")
        if status != 200:
            raise Failed("the dashboard answered %d" % status)
        token = csrf_token(body.decode("utf-8", "replace"))
        if token is None:
            raise Failed("the dashboard holds no CSRF token")
        return token

    def delete(self, install_id, csrf):
        status, _, _ = self.call(
            "POST", "/api/devices/%s/delete" % install_id, b"", {CSRF_HEADER: csrf}
        )
        if status == 404:
            raise Failed("no device %s to delete" % install_id)
        if status != 204:
            raise Failed("the deletion answered %d" % status)

    def listed(self, prefix):
        """How many devices the dashboard lists whose id starts with `prefix`."""
        status, _, body = self.call("GET", "/api/devices?" + urllib.parse.urlencode({"prefix": prefix}))
        if status != 200:
            raise Failed("the device list answered %d" % status)
        try:
            return int(json.loads(body.decode("utf-8"))["total"])
        except (ValueError, KeyError, TypeError):
            raise Failed("the device list is not the dashboard's JSON")

    def logout(self, csrf):
        """Ends the session; it would expire by itself in 12 hours."""
        try:
            self.call("POST", "/logout", b"", {CSRF_HEADER: csrf})
        except Failed:
            pass


def read_text(path, what):
    try:
        with open(path, encoding="utf-8") as file:
            return file.read()
    except (OSError, UnicodeDecodeError) as error:
        raise Failed("%s %s: %s" % (what, path, error.__class__.__name__), 2)


def run(args):
    install_id = args.id.strip().lower()
    if not INSTALL_ID.match(install_id):
        raise Failed("not an install id (a lowercase UUID v4)", 2)
    if not loopback_or_https(args.admin):
        raise Failed("--admin: http on 127.0.0.1 or https only (the password goes there)", 2)
    password = read_text(args.password_file, "the password file").rstrip("\r\n")
    if not password:
        raise Failed("the password file is empty", 2)
    try:
        secret = base32_decode(read_text(args.totp_file, "the TOTP file"))
    except ValueError:
        raise Failed("the TOTP file holds no base32 secret", 2)

    dashboard = Dashboard(args.admin)
    dashboard.login(password, secret)
    csrf = dashboard.csrf()
    try:
        dashboard.delete(install_id, csrf)
        print("deleted %s" % install_id)
        left = dashboard.listed(install_id[:8])
    finally:
        dashboard.logout(csrf)
    if left:
        raise Failed("%d device(s) whose id starts with %s still listed" % (left, install_id[:8]))
    print("gone: no device's id starts with %s" % install_id[:8])


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--password-file", required=True, help="the admin password, on one line")
    parser.add_argument("--totp-file", required=True, help="the base32 TOTP secret (admin.totp)")
    parser.add_argument("--admin", default=ADMIN, help="the admin listener (default %(default)s)")
    parser.add_argument("id", help="the full install id to delete")
    args = parser.parse_args()
    try:
        run(args)
    except Failed as failed:
        print(str(failed), file=sys.stderr)
        return failed.status
    return 0


if __name__ == "__main__":
    sys.exit(main())
