import kotlinx.coroutines.*
import uniffi.uniffi_bindgen_tests.*

// Simple functions
runBlocking {
    assert(asyncRoundtripU8(42.toUByte()) == 42.toUByte())
    assert(asyncRoundtripI8((-42).toByte()) == (-42).toByte())
    assert(asyncRoundtripU16(42.toUShort()) == 42.toUShort())
    assert(asyncRoundtripI16((-42).toShort()) == (-42).toShort())
    assert(asyncRoundtripU32(42u) == 42u)
    assert(asyncRoundtripI32(-42) == -42)
    assert(asyncRoundtripU64(42uL) == 42uL)
    assert(asyncRoundtripI64(-42L) == -42L)
    assert(asyncRoundtripF32(0.5f) == 0.5f)
    assert(asyncRoundtripF64(-0.5) == -0.5)
    assert(asyncRoundtripString("hi") == "hi")
    assert(asyncRoundtripVec(listOf(42u)) == listOf(42u))
    assert(asyncRoundtripMap(mapOf("hello" to "world")) == mapOf("hello" to "world"))
}

// Errors
runBlocking {
    try {
        asyncThrowError()
        throw RuntimeException("Expected TestException.Failure1")
    } catch(e: TestException.Failure1) {
        // expected
    }
}

// Objects and methods
runBlocking {
    val obj = AsyncInterface("Alice")
    assert(obj.name() == "Alice")

    val obj2 = asyncRoundtripObj(obj)
    assert(obj2.name() == "Alice")
}


// Async callback interfaces
class AsyncCallbackImpl(var value: UInt) : TestAsyncCallbackInterface {
    val entered = CompletableDeferred<Boolean>()
    val resumeCallback = CompletableDeferred<Unit>()
    var calls = 0

    override suspend fun noop() {
        calls++
        entered.complete(isReentrantCallback())
        resumeCallback.await()
        check(!isReentrantCallback())
    }

    override suspend fun getValue(): UInt {
        check(currentCoroutineContext()[kotlin.coroutines.ContinuationInterceptor] === Dispatchers.Unconfined)
        return this.value
    }

    override suspend fun setValue(value: UInt) {
        this.value = value
    }

    override suspend fun throwIfEqual(numbers: CallbackInterfaceNumbers): CallbackInterfaceNumbers {
        check(currentCoroutineContext()[kotlin.coroutines.ContinuationInterceptor] === Dispatchers.Unconfined)
        if (numbers.a == numbers.b) {
            throw TestException.Failure1()
        }
        return numbers
    }
}

runBlocking {
    val cbi = AsyncCallbackImpl(42u)
    // This runBlocking thread can release the callback only after the first poll returns.
    val polls = async { countCallbackPolls(cbi) }
    check(cbi.entered.await()) // The callback saw the borrow held by the Rust poll.
    check(!polls.isCompleted)
    cbi.resumeCallback.complete(Unit)
    check(polls.await() >= 2u)
    check(cbi.calls == 1)

    assert(invokeTestAsyncCallbackInterfaceGetValue(cbi) == 42u)

    invokeTestAsyncCallbackInterfaceSetValue(cbi, 43u)
    assert(invokeTestAsyncCallbackInterfaceGetValue(cbi) == 43u)

    try {
       invokeTestAsyncCallbackInterfaceThrowIfEqual(
            cbi,
            CallbackInterfaceNumbers(a=10u, b=10u)
        )
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // expected
    }

    assert(invokeTestAsyncCallbackInterfaceThrowIfEqual(
        cbi,
        CallbackInterfaceNumbers(a=10u, b=11u)
    ) == CallbackInterfaceNumbers(a=10u, b=11u))
}

// Async callback interfaces with fallible methods that return non-record values
class AsyncFallibleCallbackImpl : TestAsyncFallibleCallbackInterface {
    override suspend fun getU64(fail: Boolean): ULong {
        if (fail) {
            throw TestException.Failure1()
        }
        return 42uL
    }

    override suspend fun getBool(fail: Boolean): Boolean {
        if (fail) {
            throw TestException.Failure1()
        }
        return true
    }

    override suspend fun getString(fail: Boolean): String {
        if (fail) {
            throw TestException.Failure1()
        }
        return "hello"
    }

    override suspend fun getOptionalString(fail: Boolean): String? {
        if (fail) {
            throw TestException.Failure1()
        }
        return null
    }
}

suspend fun assertThrowsFailure1(block: suspend () -> Unit) {
    try {
        block()
        throw RuntimeException("Expected TestException.Failure1")
    } catch (e: TestException.Failure1) {
        // expected
    }
}

runBlocking {
    val cbi = AsyncFallibleCallbackImpl()

    assert(invokeTestAsyncFallibleCallbackInterfaceGetU64(cbi, false) == 42uL)
    assert(invokeTestAsyncFallibleCallbackInterfaceGetBool(cbi, false))
    assert(invokeTestAsyncFallibleCallbackInterfaceGetString(cbi, false) == "hello")
    assert(invokeTestAsyncFallibleCallbackInterfaceGetOptionalString(cbi, false) == null)

    assertThrowsFailure1 { invokeTestAsyncFallibleCallbackInterfaceGetU64(cbi, true) }
    assertThrowsFailure1 { invokeTestAsyncFallibleCallbackInterfaceGetBool(cbi, true) }
    assertThrowsFailure1 { invokeTestAsyncFallibleCallbackInterfaceGetString(cbi, true) }
    assertThrowsFailure1 { invokeTestAsyncFallibleCallbackInterfaceGetOptionalString(cbi, true) }
}

// Callback interface whose async method is a hand-written boxed future (no `#[async_trait]`).
// It should be exposed as a `suspend fun` and behave like any other async callback method.
class BoxedFutureCallbackImpl : BoxedFutureTrait {
    override suspend fun reply(ms: UShort, who: String): String {
        return "Hello, $who!"
    }
}

runBlocking {
    val cbi = BoxedFutureCallbackImpl()
    assert(invokeBoxedFutureTrait(cbi, 1.toUShort(), "Alice") == "Hello, Alice!")
    assert(invokeBoxedFutureTrait(cbi, 2.toUShort(), "Bob") == "Hello, Bob!")
}
