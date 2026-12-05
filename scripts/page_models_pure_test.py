#!/usr/bin/env python3
# Copyright 2026 Jani Tarvainen
# SPDX-License-Identifier: Apache-2.0
"""Obeya's own tests of its .tehas/architecture.toml patterns. They live apart from
architecture_test.py, which is tehas-standard's file, byte for byte, in every
tehas repository. Run: python3 -I scripts/page_models_pure_test.py"""

import os
import re
import sys
import unittest

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import architecture  # noqa: E402


class PageModelsPure(unittest.TestCase):
    """The repository's own page-models-pure pattern: each clock and locale
    read it names is caught, and its near miss is not."""

    @classmethod
    def setUpClass(cls):
        path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".tehas", "architecture.toml")
        with open(path, "rb") as f:
            checks = architecture.tomllib.load(f)["check"]
        cls.pattern = re.compile(next(c for c in checks if c["id"] == "page-models-pure")["pattern"])

    def caught(self, line):
        return self.pattern.search(line) is not None

    def test_intl_is_caught(self):
        self.assertTrue(self.caught("const f = new Intl.DateTimeFormat(lang);"))
        self.assertFalse(self.caught("/** @param {Intl} f */ const internal = intl(x);"))

    def test_date_without_new_is_caught(self):
        self.assertTrue(self.caught("const today = Date();"))
        self.assertTrue(self.caught("return String(Date());"))
        self.assertTrue(self.caught("return Date ();"))
        self.assertFalse(self.caught("const d = new Date(at);"))
        self.assertFalse(self.caught("const day = toDate(at) + getDate + $Date(at) + a.Date(at);"))

    def test_any_spacing_after_new_is_new(self):
        for sp in ("  ", "\t", " \t "):
            self.assertFalse(self.caught(f"const d = new{sp}Date(at);"), repr(sp))
        self.assertTrue(self.caught("const d = renew Date(at);"))

    def test_new_date_without_an_argument_is_caught(self):
        for line in ("const d = new Date();", "const d = new Date( );", "const d = new  Date(\t);",
                     "const d = new Date;", "return new Date.prototype.constructor;"):
            self.assertTrue(self.caught(line), line)
        self.assertFalse(self.caught("const d = new Date(at); const e = new Date (at);"))

    def test_new_date_with_more_than_one_argument_is_caught(self):
        self.assertTrue(self.caught("const d = new Date(y, m, 1);"))
        self.assertTrue(self.caught("const d = new Date(f(y), m);"))
        self.assertFalse(self.caught("const d = new Date(Date.UTC(y, m, 1));"))
        self.assertFalse(self.caught("const d = new Date(at), e = new Date(f(a, b));"))

    def test_a_date_as_a_string_is_caught(self):
        for line in ("return new Date(at).toString();", "return new Date(Date.UTC(y, m)) . toString ();",
                     "return d.toDateString();", "return d.toTimeString();",
                     "return String(new Date(at));", "return String( new  Date(at));",
                     "return `at ${new Date(at)}`;", "return `at ${ new Date(at)}`;"):
            self.assertTrue(self.caught(line), line)
        for line in ("return new Date(at).toISOString();", "return d.toUTCString() + n.toString();",
                     "return (n + 1).toString(); const s = x.toString();", "return String(n);",
                     "return `at ${n}`;", "return `${fmt(at)}`;"):
            self.assertFalse(self.caught(line), line)

    def test_locale_compare_is_caught(self):
        for line in ("return String(x).localeCompare(String(y));", "return a.title . localeCompare (b.title, \"en\");"):
            self.assertTrue(self.caught(line), line)
        for line in ("return z.compare(String(x), String(y));", "// sorted as localeCompare would, by Local's compare",
                     "const localeCompared = order.compare(a, b);"):
            self.assertFalse(self.caught(line), line)

    def test_date_parse_is_caught(self):
        self.assertTrue(self.caught('const t = Date.parse(r.at || "");'))
        self.assertFalse(self.caught("const t = parse(r.at); const u = r.date.parsed;"))

    def test_the_local_getters_are_caught(self):
        for g in ("getMonth", "getFullYear", "getYear", "getMinutes", "getSeconds", "getMilliseconds",
                  "getHours", "getDay", "getDate"):
            self.assertTrue(self.caught(f"const x = d.{g}();"), g)

    def test_the_utc_getters_and_get_time_are_not(self):
        for g in ("getUTCMonth", "getUTCFullYear", "getUTCMinutes", "getUTCHours", "getTime"):
            self.assertFalse(self.caught(f"const x = d.{g}();"), g)
        self.assertFalse(self.caught("const m = local.month; const y = local.fullYear;"))

    def test_the_local_setters_are_caught(self):
        for s in ("setHours", "setDate", "setMonth", "setFullYear", "setYear", "setMinutes", "setSeconds",
                  "setMilliseconds"):
            self.assertTrue(self.caught(f"d.{s}(1);"), s)

    def test_the_utc_setters_and_set_time_are_not(self):
        for s in ("setUTCHours", "setUTCDate", "setUTCMonth", "setUTCFullYear", "setUTCMinutes", "setTime"):
            self.assertFalse(self.caught(f"d.{s}(1);"), s)
        self.assertFalse(self.caught("store.set(k, v); const setHours = 1; m.setDated = true;"))


if __name__ == "__main__":
    unittest.main()
