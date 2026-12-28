from test_package.uniffi_bindgen_tests import *
import unittest


class TraitImpl(TestTraitInterface):
    ref_count = 0

    def __init__(self, value):
        self.value = value
        TraitImpl.ref_count += 1

    def __del__(self):
        TraitImpl.ref_count -= 1

    def noop(self):
        pass

    def get_value(self):
        return self.value

    def set_value(self, value):
        self.value = value

    def throw_if_equal(self, numbers):
        if numbers.a == numbers.b:
            raise TestError.Failure1()
        return numbers

    def roundtrip_record(self, value):
        return value

    def roundtrip_enum(self, value):
        return value

    def roundtrip_interface(self, value):
        return value

class TestTraitInterfaces(unittest.TestCase):
    def check_rust_impl(self, rust_trait_impl):
        rust_trait_impl.noop()
        self.assertEqual(rust_trait_impl.get_value(), 42)
        rust_trait_impl.set_value(43)
        self.assertEqual(rust_trait_impl.get_value(), 43)
        with self.assertRaises(TestError.Failure1):
            rust_trait_impl.throw_if_equal(CallbackInterfaceNumbers(a=10, b=10))
        self.assertEqual(
            rust_trait_impl.throw_if_equal(CallbackInterfaceNumbers(a=10, b=11)),
            CallbackInterfaceNumbers(a=10, b=11))
        self.assertEqual(rust_trait_impl.roundtrip_record(SimpleRec(a=10)), SimpleRec(a=10))
        self.assertEqual(
            rust_trait_impl.roundtrip_enum(EnumWithData.A(10, 20)),
            EnumWithData.A(10, 20))
        self.assertEqual(rust_trait_impl.roundtrip_interface(TestInterface(20)).get_value(), 20)

    def check_py_impl(self, py_trait_impl):
        invoke_test_trait_interface_noop(py_trait_impl)
        self.assertEqual(invoke_test_trait_interface_get_value(py_trait_impl), 42)
        invoke_test_trait_interface_set_value(py_trait_impl, 43)
        self.assertEqual(invoke_test_trait_interface_get_value(py_trait_impl), 43)
        with self.assertRaises(TestError.Failure1):
            invoke_test_trait_interface_throw_if_equal(
                py_trait_impl,
                CallbackInterfaceNumbers(a=10, b=10)
            )

        self.assertEqual(
            invoke_test_trait_interface_throw_if_equal(
                py_trait_impl,
                CallbackInterfaceNumbers(a=10, b=11)
            ),
            CallbackInterfaceNumbers(a=10, b=11)
        )
        self.assertEqual(
            invoke_test_trait_interface_roundtrip_record(py_trait_impl, SimpleRec(a=10)),
            SimpleRec(a=10))
        self.assertEqual(
            invoke_test_trait_interface_roundtrip_enum(py_trait_impl, EnumWithData.A(10, 20)),
            EnumWithData.A(10, 20))
        self.assertEqual(
            invoke_test_trait_interface_roundtrip_interface(py_trait_impl, TestInterface(20)).get_value(),
            20)

    def test_rust_impl(self):
        self.check_rust_impl(create_test_trait_interface(42))

    def test_rust_impl_roundtripped(self):
        impl = roundtrip_test_trait_interface(create_test_trait_interface(42))
        self.check_rust_impl(impl)

    def test_rust_impl_roundtripped_list(self):
        impl = roundtrip_test_trait_interface_list([create_test_trait_interface(42)])[0]
        self.check_rust_impl(impl)

    def test_py_impl(self):
        self.check_py_impl(TraitImpl(42))
        self.assertEqual(TraitImpl.ref_count, 0)

    def test_py_impl_roundtripped(self):
        impl = roundtrip_test_trait_interface(TraitImpl(42))
        self.check_py_impl(impl)
        del impl
        self.assertEqual(TraitImpl.ref_count, 0)

    def test_py_impl_roundtripped_list(self):
        impl = roundtrip_test_trait_interface_list([TraitImpl(42)])[0]
        self.check_py_impl(impl)
        del impl
        self.assertEqual(TraitImpl.ref_count, 0)

    def test_rust_impl_roundtripped_optional(self):
        self.assertIsNone(roundtrip_optional_test_trait_interface(None))
        impl = roundtrip_optional_test_trait_interface(create_test_trait_interface(42))
        self.check_rust_impl(impl)

    def test_py_impl_roundtripped_optional(self):
        impl = roundtrip_optional_test_trait_interface(TraitImpl(42))
        self.check_py_impl(impl)
        del impl
        self.assertEqual(TraitImpl.ref_count, 0)

class AsyncTraitImpl(AsyncTestTraitInterface):
    ref_count = 0

    def __init__(self, value):
        self.value = value
        AsyncTraitImpl.ref_count += 1

    def __del__(self):
        AsyncTraitImpl.ref_count -= 1

    async def noop(self):
        pass

    async def get_value(self):
        return self.value

    async def set_value(self, value):
        self.value = value

    async def throw_if_equal(self, numbers):
        if numbers.a == numbers.b:
            raise TestError.Failure1()
        return numbers

class TestAsyncTraitInterfaces(unittest.IsolatedAsyncioTestCase):
    async def check_async_rust_impl(self, async_rust_trait_impl):
        await async_rust_trait_impl.noop()
        self.assertEqual(await async_rust_trait_impl.get_value(), 42)
        await async_rust_trait_impl.set_value(43)
        self.assertEqual(await async_rust_trait_impl.get_value(), 43)
        with self.assertRaises(TestError.Failure1):
            await async_rust_trait_impl.throw_if_equal(CallbackInterfaceNumbers(a=10, b=10))
        self.assertEqual(
            await async_rust_trait_impl.throw_if_equal(CallbackInterfaceNumbers(a=10, b=11)),
            CallbackInterfaceNumbers(a=10, b=11))

    async def check_async_py_impl(self, async_py_trait_impl):
        await invoke_async_test_trait_interface_noop(async_py_trait_impl)
        self.assertEqual(await invoke_async_test_trait_interface_get_value(async_py_trait_impl), 42)
        await invoke_async_test_trait_interface_set_value(async_py_trait_impl, 43)
        self.assertEqual(await invoke_async_test_trait_interface_get_value(async_py_trait_impl), 43)
        with self.assertRaises(TestError.Failure1):
            await invoke_async_test_trait_interface_throw_if_equal(
                async_py_trait_impl,
                CallbackInterfaceNumbers(a=10, b=10)
            )

        self.assertEqual(
            await invoke_async_test_trait_interface_throw_if_equal(
                async_py_trait_impl,
                CallbackInterfaceNumbers(a=10, b=11)
            ),
            CallbackInterfaceNumbers(a=10, b=11)
        )

    async def test_async_rust_impl(self):
        await self.check_async_rust_impl(create_async_test_trait_interface(42))

    async def test_async_rust_impl_roundtripped(self):
        impl = roundtrip_async_test_trait_interface(create_async_test_trait_interface(42))
        await self.check_async_rust_impl(impl)

    async def test_async_rust_impl_roundtripped_list(self):
        impl = roundtrip_async_test_trait_interface_list([create_async_test_trait_interface(42)])[0]
        await self.check_async_rust_impl(impl)

    async def test_async_py_impl(self):
        await self.check_async_py_impl(AsyncTraitImpl(42))
        self.assertEqual(AsyncTraitImpl.ref_count, 0)

    async def test_async_py_impl_roundtripped(self):
        impl = roundtrip_async_test_trait_interface(AsyncTraitImpl(42))
        await self.check_async_py_impl(impl)
        del impl
        self.assertEqual(AsyncTraitImpl.ref_count, 0)

    async def test_async_py_impl_roundtripped_list(self):
        impl = roundtrip_async_test_trait_interface_list([AsyncTraitImpl(42)])[0]
        await self.check_async_py_impl(impl)
        del impl
        self.assertEqual(AsyncTraitImpl.ref_count, 0)

class AsyncTraitProviderImpl(AsyncTestTraitInterfaceProvider):
    async def roundtrip_trait_interface(self, interface):
        return interface

    async def create_or_throw(self, value):
        if value == 0:
            raise TestError.Failure1()
        return TraitImpl(value)

class TestAsyncTraitInterfaceProviders(unittest.IsolatedAsyncioTestCase):
    async def test_roundtrip_rust_impl(self):
        impl = await invoke_async_test_trait_interface_provider_roundtrip_trait_interface(
            AsyncTraitProviderImpl(), create_test_trait_interface(42))
        self.assertEqual(impl.get_value(), 42)

    async def test_roundtrip_py_impl(self):
        impl = await invoke_async_test_trait_interface_provider_roundtrip_trait_interface(
            AsyncTraitProviderImpl(), TraitImpl(42))
        self.assertEqual(invoke_test_trait_interface_get_value(impl), 42)
        del impl
        self.assertEqual(TraitImpl.ref_count, 0)

    async def test_create_or_throw(self):
        impl = await invoke_async_test_trait_interface_provider_create_or_throw(
            AsyncTraitProviderImpl(), 42)
        self.assertEqual(invoke_test_trait_interface_get_value(impl), 42)
        del impl
        self.assertEqual(TraitImpl.ref_count, 0)
        with self.assertRaises(TestError.Failure1):
            await invoke_async_test_trait_interface_provider_create_or_throw(
                AsyncTraitProviderImpl(), 0)

class TestRustOnlyTraitInterfaces(unittest.TestCase):
    def check_rust_only_impl(self, impl):
        with self.assertRaises(TestError.Failure1):
            impl.throw_if_equal(CallbackInterfaceNumbers(a=10, b=10))
        self.assertEqual(
            impl.throw_if_equal(CallbackInterfaceNumbers(a=10, b=11)),
            CallbackInterfaceNumbers(a=10, b=11)
        )

    def test_rust_only_impl(self):
        self.check_rust_only_impl(create_rust_only_test_trait_interface())

class ForeignOnlyImpl(TestForeignOnlyTraitInterface):
    def throw_if_equal(self, numbers):
        if numbers.a == numbers.b:
            raise TestError.Failure1()
        return numbers

class TestForeignOnlyTraitInterfaces(unittest.TestCase):
    def check_foreign_only_impl(self, impl):
        with self.assertRaises(TestError.Failure1):
            invoke_test_foreign_only_trait_throw_if_equal(impl, CallbackInterfaceNumbers(a=10, b=10))
        self.assertEqual(
            invoke_test_foreign_only_trait_throw_if_equal(impl, CallbackInterfaceNumbers(a=10, b=11)),
            CallbackInterfaceNumbers(a=10, b=11)
        )

    def test_foreign_only_impl(self):
        self.check_foreign_only_impl(ForeignOnlyImpl())

    def test_foreign_only_impl_roundtripped(self):
        self.check_foreign_only_impl(roundtrip_test_foreign_only_trait(ForeignOnlyImpl()))

class DebugTraitImpl(TestDebugTraitInterface):
    def get_value(self):
        return 42

class TestDebugTraitInterfaces(unittest.TestCase):
    def test_debug_supertrait(self):
        self.assertEqual(invoke_test_debug_trait_interface_get_value(DebugTraitImpl()), 42)
        self.assertTrue(test_debug_trait_interface_has_debug_output(DebugTraitImpl()))

if __name__ == '__main__':
    unittest.main()
