# `match` statements need Python 3.10. `pattern_matching.py` only imports this file on 3.10 and
# later, so that older versions skip these tests instead of failing with a `SyntaxError`.
from test_package.uniffi_bindgen_tests import *
import unittest

def describe_enum(value):
    match value:
        case EnumWithData.A(value=a, value2=b):
            return f"A {a} {b}"
        case EnumWithData.B(string, number):
            return f"B {string} {number}"
        case EnumWithData.C():
            return "C"

class TestPatternMatching(unittest.TestCase):
    def test_tuple_variant_positional_pattern(self):
        self.assertEqual(describe_enum(EnumWithData.B("Ten", 10)), "B Ten 10")
        self.assertEqual(describe_enum(roundtrip_enum_with_data(EnumWithData.B("Ten", 10))), "B Ten 10")

    def test_other_variants(self):
        self.assertEqual(describe_enum(EnumWithData.A(10, 20)), "A 10 20")
        self.assertEqual(describe_enum(EnumWithData.C()), "C")

    def test_tuple_error_variant_positional_pattern(self):
        with self.assertRaises(TestError.Failure3) as cm:
            func_with_error(50)
        match cm.exception:
            case TestError.Failure3(code):
                self.assertEqual(code, 50)
            case _:
                self.fail(f"unexpected error: {cm.exception!r}")
