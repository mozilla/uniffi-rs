import kotlinx.coroutines.*
import uniffi.uniffi_bindgen_tests.*

class TraitImpl(var value: UInt) : TestTraitInterface {
    override fun noop() { }

    override fun getValue(): UInt {
        return this.value
    }

    override fun setValue(value: UInt) {
        this.value = value
    }

    override fun throwIfEqual(numbers: CallbackInterfaceNumbers): CallbackInterfaceNumbers {
        if (numbers.a == 6u && numbers.b == 7u) {
            throw UnexpectedFailure()
        } else if (numbers.a == numbers.b) {
            throw TestException.Failure1()
        }
        return numbers
    }

    override fun roundtripRecord(value: SimpleRec): SimpleRec = value

    override fun roundtripEnum(value: EnumWithData): EnumWithData = value

    override fun roundtripInterface(value: TestInterface): TestInterface = value
}

// Unexpected error that we'll throw.
//
// This inherits from Throwable, since we want to support errors that don't subclass Exception
// (https://github.com/mozilla/uniffi-rs/issues/2903)
class UnexpectedFailure : Throwable("unexpected failure")

fun checkRustImpl(rustTraitImpl: TestTraitInterface) {
    rustTraitImpl.noop()
    assert(rustTraitImpl.getValue() == 42u)
    rustTraitImpl.setValue(43u)
    assert(rustTraitImpl.getValue() == 43u)
    try {
        rustTraitImpl.throwIfEqual(CallbackInterfaceNumbers(a=10u, b=10u))
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // Expected
    }
    assert(
        rustTraitImpl.throwIfEqual(CallbackInterfaceNumbers(a=10u, b=11u)) ==
        CallbackInterfaceNumbers(a=10u, b=11u)
    )
    assert(rustTraitImpl.roundtripRecord(SimpleRec(a=10.toUByte())) == SimpleRec(a=10.toUByte()))
    assert(
        rustTraitImpl.roundtripEnum(EnumWithData.A(10.toUByte(), 20.toUShort())) ==
        EnumWithData.A(10.toUByte(), 20.toUShort())
    )
    assert(rustTraitImpl.roundtripInterface(TestInterface(20u)).getValue() == 20u)
}

fun checkKtImpl(ktTraitImpl: TestTraitInterface) {
    invokeTestTraitInterfaceNoop(ktTraitImpl)
    assert(invokeTestTraitInterfaceGetValue(ktTraitImpl) == 42u)
    invokeTestTraitInterfaceSetValue(ktTraitImpl, 43u)
    assert(invokeTestTraitInterfaceGetValue(ktTraitImpl) == 43u)

    try {
        invokeTestTraitInterfaceThrowIfEqual(
            ktTraitImpl,
            CallbackInterfaceNumbers(a=10u, b=10u)
        )
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // Expected
    }
    // Test unexpected errors
    try {
        invokeTestTraitInterfaceThrowIfEqual(
            ktTraitImpl,
            CallbackInterfaceNumbers(a=6u, b=7u)
        )
        throw RuntimeException("Expected Kotlin implementation to throw an UnexpectedFailure")
    } catch(e: TestException.Failure2) {
        assert(e.data.contains("unexpected failure"))
    }

    assert(
        invokeTestTraitInterfaceThrowIfEqual(
            ktTraitImpl,
            CallbackInterfaceNumbers(a=10u, b=11u)
        ) == CallbackInterfaceNumbers(a=10u, b=11u)
    )
    assert(
        invokeTestTraitInterfaceRoundtripRecord(ktTraitImpl, SimpleRec(a=10.toUByte())) ==
        SimpleRec(a=10.toUByte())
    )
    assert(
        invokeTestTraitInterfaceRoundtripEnum(ktTraitImpl, EnumWithData.A(10.toUByte(), 20.toUShort())) ==
        EnumWithData.A(10.toUByte(), 20.toUShort())
    )
    assert(invokeTestTraitInterfaceRoundtripInterface(ktTraitImpl, TestInterface(20u)).getValue() == 20u)
}

checkRustImpl(createTestTraitInterface(42u))
checkRustImpl(
    roundtripTestTraitInterface(createTestTraitInterface(42u))
)
checkRustImpl(
    roundtripTestTraitInterfaceList(listOf(createTestTraitInterface(42u)))[0]
)

checkKtImpl(TraitImpl(42u))
checkKtImpl(roundtripTestTraitInterface(TraitImpl(42u)))
checkKtImpl(
    roundtripTestTraitInterfaceList(listOf(TraitImpl(42u)))[0]
)

// Optional variants: check that a null interface roundtrips as null and that a non-null one still
// works after being lifted/lowered through an `Option`.
assert(roundtripOptionalTestTraitInterface(null) == null)
checkRustImpl(roundtripOptionalTestTraitInterface(createTestTraitInterface(42u))!!)
checkKtImpl(roundtripOptionalTestTraitInterface(TraitImpl(42u))!!)

class AsyncTraitImpl(var value: UInt) : AsyncTestTraitInterface {
    override suspend fun noop() { }

    override suspend fun getValue(): UInt {
        return this.value
    }

    override suspend fun setValue(value: UInt) {
        this.value = value
    }

    override suspend fun throwIfEqual(numbers: CallbackInterfaceNumbers): CallbackInterfaceNumbers {
        if (numbers.a == numbers.b) {
            throw TestException.Failure1()
        }
        return numbers
    }
}

suspend fun checkAsyncRustImpl(rustTraitImpl: AsyncTestTraitInterface) {
    rustTraitImpl.noop()
    assert(rustTraitImpl.getValue() == 42u)
    rustTraitImpl.setValue(43u)
    assert(rustTraitImpl.getValue() == 43u)
    try {
        rustTraitImpl.throwIfEqual(CallbackInterfaceNumbers(a=10u, b=10u))
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // Expected
    }
    assert(
        rustTraitImpl.throwIfEqual(CallbackInterfaceNumbers(a=10u, b=11u)) ==
        CallbackInterfaceNumbers(a=10u, b=11u)
    )
}

suspend fun checkAsyncKtImpl(ktTraitImpl: AsyncTestTraitInterface) {
    invokeAsyncTestTraitInterfaceNoop(ktTraitImpl)
    assert(invokeAsyncTestTraitInterfaceGetValue(ktTraitImpl) == 42u)
    invokeAsyncTestTraitInterfaceSetValue(ktTraitImpl, 43u)
    assert(invokeAsyncTestTraitInterfaceGetValue(ktTraitImpl) == 43u)

    try {
        invokeAsyncTestTraitInterfaceThrowIfEqual(
            ktTraitImpl,
            CallbackInterfaceNumbers(a=10u, b=10u)
        )
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // Expected
    }
    assert(
        invokeAsyncTestTraitInterfaceThrowIfEqual(
            ktTraitImpl,
            CallbackInterfaceNumbers(a=10u, b=11u)
        ) == CallbackInterfaceNumbers(a=10u, b=11u)
    )
}

runBlocking {
    checkAsyncRustImpl(createAsyncTestTraitInterface(42u))
    checkAsyncRustImpl(
        roundtripAsyncTestTraitInterface(createAsyncTestTraitInterface(42u))
    )
    checkAsyncRustImpl(
        roundtripAsyncTestTraitInterfaceList(listOf(createAsyncTestTraitInterface(42u)))[0]
    )
}

runBlocking {
    checkAsyncKtImpl(AsyncTraitImpl(42u))
    checkAsyncKtImpl(roundtripAsyncTestTraitInterface(AsyncTraitImpl(42u)))
    checkAsyncKtImpl(
        roundtripAsyncTestTraitInterfaceList(listOf(AsyncTraitImpl(42u)))[0]
    )
}

// Async trait with other trait interfaces in its method signatures
class AsyncTraitProviderImpl : AsyncTestTraitInterfaceProvider {
    override suspend fun roundtripTraitInterface(`interface`: TestTraitInterface): TestTraitInterface {
        return `interface`
    }

    override suspend fun createOrThrow(value: UInt): TestTraitInterface {
        if (value == 0u) {
            throw TestException.Failure1()
        }
        return TraitImpl(value)
    }
}

runBlocking {
    val provider = AsyncTraitProviderImpl()
    checkRustImpl(
        invokeAsyncTestTraitInterfaceProviderRoundtripTraitInterface(provider, createTestTraitInterface(42u))
    )
    checkKtImpl(invokeAsyncTestTraitInterfaceProviderRoundtripTraitInterface(provider, TraitImpl(42u)))
    checkKtImpl(invokeAsyncTestTraitInterfaceProviderCreateOrThrow(provider, 42u))
    try {
        invokeAsyncTestTraitInterfaceProviderCreateOrThrow(provider, 0u)
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // Expected
    }
}

// Rust-only trait: smoke-test for the #[uniffi::export(rust)] codegen path
fun checkRustOnlyImpl(impl: TestRustOnlyTraitInterface) {
    try {
        impl.throwIfEqual(CallbackInterfaceNumbers(a=10u, b=10u))
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // expected
    }
    assert(
        impl.throwIfEqual(CallbackInterfaceNumbers(a=10u, b=11u)) ==
        CallbackInterfaceNumbers(a=10u, b=11u)
    )
}

checkRustOnlyImpl(createRustOnlyTestTraitInterface())

// Foreign-only trait: smoke-test for the #[uniffi::export(foreign)] codegen path
class ForeignOnlyImpl : TestForeignOnlyTraitInterface {
    override fun throwIfEqual(numbers: CallbackInterfaceNumbers): CallbackInterfaceNumbers {
        if (numbers.a == numbers.b) {
            throw TestException.Failure1()
        }
        return numbers
    }
}

// Resolve this callback on an attached Rust thread before its method is cached.
// The system class loader cannot see the bindings loaded by the script runner.
val numbers = CallbackInterfaceNumbers(10u, 11u)
assert(invokeForeignTraitOnRustThread(ForeignOnlyImpl(), numbers) == numbers)

fun checkForeignOnlyImpl(impl: TestForeignOnlyTraitInterface) {
    try {
        invokeTestForeignOnlyTraitThrowIfEqual(impl, CallbackInterfaceNumbers(a=10u, b=10u))
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // expected
    }
    assert(
        invokeTestForeignOnlyTraitThrowIfEqual(impl, CallbackInterfaceNumbers(a=10u, b=11u)) ==
        CallbackInterfaceNumbers(a=10u, b=11u)
    )
}

checkForeignOnlyImpl(ForeignOnlyImpl())
checkForeignOnlyImpl(roundtripTestForeignOnlyTrait(ForeignOnlyImpl()))

// Trait interface with a `Debug` supertrait
class DebugTraitImpl : TestDebugTraitInterface {
    override fun getValue(): UInt {
        return 42u
    }
}

assert(invokeTestDebugTraitInterfaceGetValue(DebugTraitImpl()) == 42u)
assert(testDebugTraitInterfaceHasDebugOutput(DebugTraitImpl()))
