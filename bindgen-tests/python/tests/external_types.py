from test_package.uniffi_bindgen_tests import *
from test_package.ext_types_renamed import (ExternalRec, ExternalEnum, ExternalInterface,
    ExternalNestedRec, roundtrip_ext_record_from_ext_types, roundtrip_ext_nested_rec_from_ext_types,
    roundtrip_ext_enums_from_ext_types)
import unittest

class RemoteErrorCallbackImpl(TestRemoteErrorCallback):
    def get_value(self):
        raise ValueError("unexpected failure")

class TestExternalTypes(unittest.TestCase):
    def test_external_types(self):
        self.assertEqual(roundtrip_ext_record(ExternalRec(a=42)), ExternalRec(a=42))

        self.assertEqual(roundtrip_ext_enum( ExternalEnum.TWO), ExternalEnum.TWO)

        interface = ExternalInterface(20)
        self.assertEqual(roundtrip_ext_interface(interface).get_value(), 20)

        self.assertEqual(roundtrip_ext_custom_type(100), 100)

        self.assertEqual(
            roundtrip_ext_nested_rec(
                ExternalNestedRec(en=ExternalEnum.ONE, rec=ExternalRec(a=67))
            ),
            ExternalNestedRec(en=ExternalEnum.ONE, rec=ExternalRec(a=67)),
         )

        # Slightly different versions of some of the above functions
        self.assertEqual(roundtrip_ext_record_from_ext_types(ExternalRec(a=42)), ExternalRec(a=42))
        self.assertEqual(
            roundtrip_ext_nested_rec_from_ext_types(
                ExternalNestedRec(en=ExternalEnum.ONE, rec=ExternalRec(a=67))
            ),
            ExternalNestedRec(en=ExternalEnum.ONE, rec=ExternalRec(a=67)),
         )

    # Composite types that contain external types
    def test_composite_types(self):
        ext_enums = [ExternalEnum.ONE, ExternalEnum.THREE]
        self.assertEqual(roundtrip_ext_enums(ext_enums), ext_enums)
        self.assertEqual(roundtrip_ext_enums_from_ext_types(ext_enums), ext_enums)
        bool_ext_enum_map = {True: ExternalEnum.ONE, False: ExternalEnum.TWO}
        self.assertEqual(roundtrip_bool_ext_enum_map(bool_ext_enum_map), bool_ext_enum_map)

    # Unexpected errors are converted with the `From` impl from the crate that defines the remote error
    def test_remote_error_callback(self):
        with self.assertRaises(RemoteError.Unexpected) as cm:
            invoke_test_remote_error_callback_get_value(RemoteErrorCallbackImpl())
        self.assertIn("unexpected failure", cm.exception.reason)

if __name__ == '__main__':
    unittest.main()
