from test_package.uniffi_bindgen_tests import *
import unittest

class CallbackImpl(TestLargeArgsCallbackInterface):
    def large_args(self, a, b, c, d, e, f):
        return NestedLargeRec(a=a, b=b, c=c, d=d, e=e, f=f)

class AsyncCallbackImpl(TestAsyncLargeArgsCallbackInterface):
    async def large_args(self, a, b, c, d, e, f):
        return NestedLargeRec(a=a, b=b, c=c, d=d, e=e, f=f)

class TestLargeArgs(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.args = create_large_args()
        self.arg_list = [
            self.args.a,
            self.args.b,
            self.args.c,
            self.args.d,
            self.args.e,
            self.args.f,
        ]

    def test_function(self):
        self.assertEqual(large_args(*self.arg_list), self.args)

    def test_function_with_ref(self):
        self.assertEqual(
            large_args_with_ref(*self.arg_list, LargeArgsTestInterface()),
            self.args,
        )

    def test_record_method(self):
        self.assertEqual(self.args.a.large_args(*self.arg_list[1:]), self.args)

    def test_interface_method(self):
        self.assertEqual(LargeArgsTestInterface().large_args(*self.arg_list), self.args)

    def test_callback_interface(self):
        self.assertEqual(
            invoke_test_large_args_callback_interface(CallbackImpl(), *self.arg_list),
            self.args,
        )

    async def test_async_function(self):
        self.assertEqual(await async_large_args(*self.arg_list), self.args)

    async def test_async_callback_interface(self):
        self.assertEqual(
            await invoke_test_async_large_args_callback_interface(AsyncCallbackImpl(), *self.arg_list),
            self.args,
        )

if __name__ == '__main__':
    unittest.main()
