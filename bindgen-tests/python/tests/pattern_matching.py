from test_package.uniffi_bindgen_tests import *
import sys
import unittest

if sys.version_info >= (3, 10):
    from pattern_matching_py310 import TestPatternMatching
else:
    @unittest.skip("`match` statements need Python 3.10")
    class TestPatternMatching(unittest.TestCase):
        def test_pattern_matching(self):
            pass

class TestTupleVariantFields(unittest.TestCase):
    def test_tuple_variant_fields(self):
        b = EnumWithData.B("Ten", 10)
        self.assertEqual(b._0, "Ten")
        self.assertEqual(b._1, 10)
        self.assertEqual(EnumWithData.B.__match_args__, ("_0", "_1"))

if __name__ == '__main__':
    unittest.main()
