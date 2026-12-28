/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

import Foundation
import uniffi_bindgen_tests

// We want to mutate traitRefCount from async swift code.
// The simplest way to do that seems to be to mark it `nonisolated(unsafe)`.
nonisolated(unsafe) var traitRefCount = 0;
// Let's use this lock whenever we mutate traitRefCount, just to make sure that everything is
// thread-safe.
nonisolated(unsafe) var traitRefCountLock = NSLock()

class TraitImpl: TestTraitInterface, @unchecked Sendable {
    var value: UInt32;

    init(value: UInt32) {
        self.value = value;
        traitRefCountLock.withLock {
            traitRefCount += 1
        }
    }

    deinit {
        traitRefCountLock.withLock {
            traitRefCount -= 1
        }
    }

    func noop() { }

    func getValue() -> UInt32 {
        return self.value;
    }

    func setValue(value: UInt32) {
        self.value = value;
    }

    func throwIfEqual(numbers: CallbackInterfaceNumbers) throws -> CallbackInterfaceNumbers {
        if numbers.a == numbers.b {
            throw TestError.Failure1
        }
        return numbers
    }

    func roundtripRecord(value: SimpleRec) -> SimpleRec { value }

    func roundtripEnum(value: EnumWithData) -> EnumWithData { value }

    func roundtripInterface(value: TestInterface) -> TestInterface { value }
}

// Test calling the Rust impl from Swift
func testRustImpl(traitImpl: TestTraitInterface) {
    traitImpl.noop();
    assert(traitImpl.getValue() == 42)
    traitImpl.setValue(value: 43);
    assert(traitImpl.getValue() == 43)
    do {
        let _ = try traitImpl.throwIfEqual(numbers: CallbackInterfaceNumbers(a: 10, b: 10))
        fatalError("expected throwIfEqual to throw")
    } catch TestError.Failure1 {
        // expected
    } catch {
        fatalError("unexpected error \(error)")
    }

    assert(
        try! traitImpl.throwIfEqual(numbers: CallbackInterfaceNumbers(a: 10, b: 11)) ==
        CallbackInterfaceNumbers(a: 10, b: 11))

    assert(traitImpl.roundtripRecord(value: SimpleRec(a: 10)) == SimpleRec(a: 10))
    assert(
        traitImpl.roundtripEnum(value: EnumWithData.a(value: 10, value2: 20)) ==
        EnumWithData.a(value: 10, value2: 20))
    assert(traitImpl.roundtripInterface(value: TestInterface(value: 20)).getValue() == 20)
}

testRustImpl(traitImpl: createTestTraitInterface(value: 42))
testRustImpl(traitImpl: roundtripTestTraitInterface(interface: createTestTraitInterface(value: 42)))
testRustImpl(traitImpl: roundtripTestTraitInterfaceList(interfaces: [createTestTraitInterface(value: 42)])[0])

assert(roundtripOptionalTestTraitInterface(interface: nil) == nil)
testRustImpl(traitImpl: roundtripOptionalTestTraitInterface(interface: createTestTraitInterface(value: 42))!)

// Test calling the Swift impl by roundtripping it through a Rust function
func testSwiftImpl(traitImpl: TestTraitInterface) {
    invokeTestTraitInterfaceNoop(interface: traitImpl)
    assert(invokeTestTraitInterfaceGetValue(interface: traitImpl) == 42)
    invokeTestTraitInterfaceSetValue(interface: traitImpl, value: 43)
    assert(invokeTestTraitInterfaceGetValue(interface: traitImpl) == 43)
    do {
        let _ = try invokeTestTraitInterfaceThrowIfEqual(
            interface: traitImpl,
            numbers: CallbackInterfaceNumbers(a: 10, b: 10)
        )
        fatalError("expected throwIfEqual to throw")
    } catch TestError.Failure1 {
        // expected
    } catch {
        fatalError("unexpected error \(error)")
    }

    assert(
        try! invokeTestTraitInterfaceThrowIfEqual(
            interface: traitImpl,
            numbers: CallbackInterfaceNumbers(a: 10, b: 11)
        ) == CallbackInterfaceNumbers(a: 10, b: 11))

    assert(
        invokeTestTraitInterfaceRoundtripRecord(interface: traitImpl, rec: SimpleRec(a: 10)) ==
        SimpleRec(a: 10))
    assert(
        invokeTestTraitInterfaceRoundtripEnum(interface: traitImpl, en: EnumWithData.a(value: 10, value2: 20)) ==
        EnumWithData.a(value: 10, value2: 20))
    assert(invokeTestTraitInterfaceRoundtripInterface(interface: traitImpl, iface: TestInterface(value: 20)).getValue() == 20)
}

testSwiftImpl(traitImpl: TraitImpl(value: 42))
testSwiftImpl(traitImpl: roundtripTestTraitInterface(interface: TraitImpl(value: 42)))
testSwiftImpl(traitImpl: roundtripTestTraitInterfaceList(interfaces: [TraitImpl(value: 42)])[0])
testSwiftImpl(traitImpl: roundtripOptionalTestTraitInterface(interface: TraitImpl(value: 42))!)

// We want to mutate asyncTraitRefCount from async swift code.
// The simplest way to do that seems to be to mark it `nonisolated(unsafe)`.
nonisolated(unsafe) var asyncTraitRefCount = 0;
// Let's use this lock whenever we mutate asyncTraitRefCount, just to make sure that everything is
// thread-safe.
nonisolated(unsafe) var asyncTraitRefCountLock = NSLock()

class AsyncTraitImpl: AsyncTestTraitInterface, @unchecked Sendable {
    var value: UInt32;

    init(value: UInt32) {
        self.value = value;
        asyncTraitRefCountLock.withLock {
            asyncTraitRefCount += 1
        }
    }

    deinit {
        asyncTraitRefCountLock.withLock {
            asyncTraitRefCount -= 1
        }
    }

    func noop() async { }

    func getValue() async -> UInt32 {
        return self.value;
    }

    func setValue(value: UInt32) async {
        self.value = value;
    }

    func throwIfEqual(numbers: CallbackInterfaceNumbers) async throws -> CallbackInterfaceNumbers {
        if numbers.a == numbers.b {
            throw TestError.Failure1
        }
        return numbers
    }
}

func testAsyncRustImpl(traitImpl: AsyncTestTraitInterface) async {
    await traitImpl.noop();
    var valueReturn = await traitImpl.getValue();
    assert(valueReturn == 42)
        await traitImpl.setValue(value: 43);
    valueReturn = await traitImpl.getValue();
    assert(valueReturn == 43)
        do {
            let _ = try await traitImpl.throwIfEqual(numbers: CallbackInterfaceNumbers(a: 10, b: 10))
                fatalError("expected throwIfEqual to throw")
        } catch TestError.Failure1 {
            // expected
        } catch {
            fatalError("unexpected error \(error)")
        }

    let numbersReturn = try! await traitImpl.throwIfEqual(numbers: CallbackInterfaceNumbers(a: 10, b: 11))
    assert(numbersReturn == CallbackInterfaceNumbers(a: 10, b: 11))
}

await testAsyncRustImpl(traitImpl: createAsyncTestTraitInterface(value: 42))
await testAsyncRustImpl(traitImpl: roundtripAsyncTestTraitInterface(interface: createAsyncTestTraitInterface(value: 42)))
await testAsyncRustImpl(traitImpl: roundtripAsyncTestTraitInterfaceList(interfaces: [createAsyncTestTraitInterface(value: 42)])[0])

func testAsyncSwiftImpl(traitImpl: AsyncTestTraitInterface) async {
    await invokeAsyncTestTraitInterfaceNoop(interface: traitImpl)
    var val = await invokeAsyncTestTraitInterfaceGetValue(interface: traitImpl)
    assert(val == 42)
    await invokeAsyncTestTraitInterfaceSetValue(interface: traitImpl, value: 43)
    val = await invokeAsyncTestTraitInterfaceGetValue(interface: traitImpl)
    assert(val == 43)
    do {
        let _ = try await invokeAsyncTestTraitInterfaceThrowIfEqual(
            interface: traitImpl,
            numbers: CallbackInterfaceNumbers(a: 10, b: 10)
        )
        fatalError("expected throwIfEqual to throw")
    } catch TestError.Failure1 {
        // expected
    } catch {
        fatalError("unexpected error \(error)")
    }

    let numbersReturn = try! await invokeAsyncTestTraitInterfaceThrowIfEqual(
        interface: traitImpl,
        numbers: CallbackInterfaceNumbers(a: 10, b: 11)
    )
    assert(numbersReturn == CallbackInterfaceNumbers(a: 10, b: 11))
}

await testAsyncSwiftImpl(traitImpl: AsyncTraitImpl(value: 42))
await testAsyncSwiftImpl(traitImpl: roundtripAsyncTestTraitInterface(interface: AsyncTraitImpl(value: 42)))
await testAsyncSwiftImpl(traitImpl: roundtripAsyncTestTraitInterfaceList(interfaces: [AsyncTraitImpl(value: 42)])[0])

// Async trait with other trait interfaces in its method signatures
final class AsyncTraitProviderImpl: AsyncTestTraitInterfaceProvider {
    func roundtripTraitInterface(interface: TestTraitInterface) async -> TestTraitInterface {
        return interface
    }

    func createOrThrow(value: UInt32) async throws -> TestTraitInterface {
        if value == 0 {
            throw TestError.Failure1
        }
        return TraitImpl(value: value)
    }
}

func testAsyncProviderImpl(provider: AsyncTestTraitInterfaceProvider) async {
    let rustImpl = await invokeAsyncTestTraitInterfaceProviderRoundtripTraitInterface(
        provider: provider,
        interface: createTestTraitInterface(value: 42)
    )
    assert(rustImpl.getValue() == 42)
    let swiftImpl = await invokeAsyncTestTraitInterfaceProviderRoundtripTraitInterface(
        provider: provider,
        interface: TraitImpl(value: 42)
    )
    assert(invokeTestTraitInterfaceGetValue(interface: swiftImpl) == 42)
    let created = try! await invokeAsyncTestTraitInterfaceProviderCreateOrThrow(provider: provider, value: 42)
    assert(invokeTestTraitInterfaceGetValue(interface: created) == 42)
    do {
        let _ = try await invokeAsyncTestTraitInterfaceProviderCreateOrThrow(provider: provider, value: 0)
        fatalError("expected createOrThrow to throw")
    } catch TestError.Failure1 {
        // expected
    } catch {
        fatalError("unexpected error \(error)")
    }
}

await testAsyncProviderImpl(provider: AsyncTraitProviderImpl())

// The previous calls created and destroyed a ton of references to the Swift-implemented trait
// interfaces, check that the refcounts have gone back to 0.
traitRefCountLock.withLock {
    assert(traitRefCount == 0)
}
asyncTraitRefCountLock.withLock {
    assert(asyncTraitRefCount == 0)
}

// Rust-only trait: smoke-test for the #[uniffi::export(rust)] codegen path
func testRustOnlyImpl(impl: TestRustOnlyTraitInterface) {
    do {
        let _ = try impl.throwIfEqual(numbers: CallbackInterfaceNumbers(a: 10, b: 10))
        fatalError("expected throwIfEqual to throw")
    } catch TestError.Failure1 {
        // expected
    } catch {
        fatalError("unexpected error \(error)")
    }
    assert(
        try! impl.throwIfEqual(numbers: CallbackInterfaceNumbers(a: 10, b: 11)) == CallbackInterfaceNumbers(a: 10, b: 11))
}

testRustOnlyImpl(impl: createRustOnlyTestTraitInterface())

// Foreign-only trait: smoke-test for the #[uniffi::export(foreign)] codegen path
class ForeignOnlyImpl: TestForeignOnlyTraitInterface, @unchecked Sendable {
    func throwIfEqual(numbers: CallbackInterfaceNumbers) throws -> CallbackInterfaceNumbers {
        if numbers.a == numbers.b {
            throw TestError.Failure1
        }
        return numbers
    }
}

func testForeignOnlyImpl(impl: TestForeignOnlyTraitInterface) {
    do {
        let _ = try invokeTestForeignOnlyTraitThrowIfEqual(
            interface: impl,
            numbers: CallbackInterfaceNumbers(a: 10, b: 10)
        )
        fatalError("expected throwIfEqual to throw")
    } catch TestError.Failure1 {
        // expected
    } catch {
        fatalError("unexpected error \(error)")
    }
    assert(
        try! invokeTestForeignOnlyTraitThrowIfEqual(
            interface: impl,
            numbers: CallbackInterfaceNumbers(a: 10, b: 11)
        ) == CallbackInterfaceNumbers(a: 10, b: 11))
}

testForeignOnlyImpl(impl: ForeignOnlyImpl())
testForeignOnlyImpl(impl: roundtripTestForeignOnlyTrait(interface: ForeignOnlyImpl()))

// Trait interface with a `Debug` supertrait
class DebugTraitImpl: TestDebugTraitInterface, @unchecked Sendable {
    func getValue() -> UInt32 {
        return 42
    }
}

assert(invokeTestDebugTraitInterfaceGetValue(interface: DebugTraitImpl()) == 42)
assert(testDebugTraitInterfaceHasDebugOutput(interface: DebugTraitImpl()))
