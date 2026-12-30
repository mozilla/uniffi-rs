from test_package.uniffi_bindgen_tests import *
import unittest

class TestCustomTypes(unittest.TestCase):
    def test_custom_type(self):
        self.assertEqual(roundtrip_custom_type1(100), 100)

    def test_custom_type_with_config(self):
        self.assertEqual(roundtrip_custom_type2({ "value": 200 }), { "value": 200 })

    def test_types(self):
        self.assertEqual(CustomType1, int)
        self.assertEqual(CustomType2, dict[str, str])

    def test_user_type_as_bridge_type(self):
        i = CustomTypeInterface(67)
        self.assertEqual(roundtrip_custom_type3(i).get_value(), 67)

    def test_optional_custom_type(self):
        i = CustomTypeInterface(67)
        self.assertEqual(roundtrip_custom_type1_opt(100), 100)
        self.assertEqual(roundtrip_custom_type2_opt({ "value": 200 }), { "value": 200 })
        self.assertEqual(roundtrip_custom_type3_opt(i).get_value(), 67)
        self.assertEqual(roundtrip_custom_type4_opt(67), 67)
        self.assertEqual(roundtrip_custom_type5_opt(67), 67)
        self.assertEqual(roundtrip_custom_type6_opt(67), 67)

        self.assertEqual(roundtrip_custom_type1_opt(None), None)
        self.assertEqual(roundtrip_custom_type2_opt(None), None)
        self.assertEqual(roundtrip_custom_type3_opt(None), None)
        self.assertEqual(roundtrip_custom_type4_opt(None), None)
        self.assertEqual(roundtrip_custom_type5_opt(None), None)
        self.assertEqual(roundtrip_custom_type6_opt(None), None)

    def generated_lines(self):
        import test_package.uniffi_bindgen_tests as module
        with open(module.__file__, encoding="utf-8") as f:
            return f.read().splitlines()

    def test_config_imports_are_not_duplicated(self):
        # `uniffi.toml` lists `typing` for `CustomType2`, which the generated code always imports.
        self.assertEqual(self.generated_lines().count("import typing"), 1)

    def test_config_imports_keep_their_order(self):
        # Config imports come after the generated code's imports, so that an alias like
        # `"arrow as datetime"` isn't overridden by `import datetime`.
        lines = self.generated_lines()
        self.assertGreater(
            lines.index("import collections as uniffi_collections"),
            lines.index("import datetime"),
        )

    def test_error_casting(self):
        self.assertEqual(try_roundtrip_custom_type1(100), 100)
        with self.assertRaises(CustomTypeError.Overflow):
            try_roundtrip_custom_type1(10000)

if __name__ == '__main__':
    unittest.main()
