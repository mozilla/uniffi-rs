# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/. */

import unittest
from datetime import datetime, timezone

# A successful import all this test really needs...
import keywords_rust
# but might as well call something.
keywords_rust._if(0)

# python/mypy tests - not keywords, but type names in strange places.
assert(keywords_rust.Return().bool == False)


# The module exports functions named after the builtins that the generated code itself uses (#3159).
class TestShadowedBuiltins(unittest.TestCase):
    def test_functions_are_exported(self):
        for name in [
            "bool", "bytearray", "bytes", "dict", "float", "getattr", "int", "isinstance", "len",
            "map", "print", "range", "repr", "str", "type",
        ]:
            self.assertTrue(getattr(keywords_rust, name)())

    def test_record(self):
        record = keywords_rust.BuiltinsRecord(
            string="hello",
            bytes=b"\x00\x01",
            int=-1,
            float=1.5,
            list=["a", "b"],
            map={"a": 1},
            set={1, 2},
        )
        self.assertEqual(keywords_rust.roundtrip_builtins_record(record), record)

    def test_enum(self):
        for value in [
            keywords_rust.BuiltinsEnum.NAMED(value="hello"),
            keywords_rust.BuiltinsEnum.TUPLE("hello", 1),
        ]:
            self.assertEqual(keywords_rust.roundtrip_builtins_enum(value), value)
            self.assertNotEqual(value, keywords_rust.BuiltinsEnum.NAMED(value="other"))
        self.assertTrue(keywords_rust.BuiltinsEnum.TUPLE("hello", 1).is_tuple())
        with self.assertRaises(TypeError):
            keywords_rust.BuiltinsEnum.TUPLE("hello")

    def test_octal_default(self):
        self.assertEqual(keywords_rust.octal_default(), 0o17)

    def test_borrowed_bytes(self):
        self.assertEqual(keywords_rust.count_borrowed_bytes(b"abc"), 3)
        self.assertEqual(keywords_rust.count_borrowed_bytes(bytearray(b"abc")), 3)

    def test_wrong_types(self):
        record = keywords_rust.BuiltinsRecord(
            string="", bytes=b"", int=0, float=0.0, list=[], map={}, set=set(),
        )
        for name, value in [("string", 1), ("bytes", ""), ("int", ""), ("float", "")]:
            valid = getattr(record, name)
            setattr(record, name, value)
            with self.assertRaises(TypeError):
                keywords_rust.roundtrip_builtins_record(record)
            setattr(record, name, valid)
        with self.assertRaises(TypeError):
            keywords_rust.count_borrowed_bytes("abc")
        with self.assertRaises(TypeError):
            keywords_rust.invoke_builtins_callback(object(), None)

    def test_callback(self):
        class Callback(keywords_rust.BuiltinsCallback):
            def call(self, error):
                if error == 0:
                    raise keywords_rust.BuiltinsError.Named("hello")
                if error == 1:
                    raise keywords_rust.BuiltinsError.Tuple(True)
                if error == 2:
                    raise RuntimeError("unexpected")
                return "ok"

        self.assertEqual(keywords_rust.invoke_builtins_callback(Callback(), None), "ok")
        with self.assertRaises(keywords_rust.BuiltinsError.Named) as cm:
            keywords_rust.invoke_builtins_callback(Callback(), 0)
        self.assertEqual(repr(cm.exception), "BuiltinsError.Named(value='hello')")
        with self.assertRaises(keywords_rust.BuiltinsError.Tuple) as cm:
            keywords_rust.invoke_builtins_callback(Callback(), 1)
        self.assertEqual(repr(cm.exception), "BuiltinsError.Tuple(True)")
        with self.assertRaises(keywords_rust.InternalError):
            keywords_rust.invoke_builtins_callback(Callback(), 2)


if __name__ == "__main__":
    unittest.main()
