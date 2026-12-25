import uniffi.uniffi_bindgen_tests.*

// the test here is just that we can successfully call a function across the FFI
testFunc()

try {
    testUnexpectedErrorFunc()
    throw RuntimeException("Expected uniffi.InternalException")
} catch (e: uniffi.InternalException) {
    assert(e.toString().contains("test panic"))
    // Expected
}

for (initialize in listOf(
    { uniffi.initialize() },
    { uniffi.uniffi_bindgen_tests.uniffi.initialize() },
)) {
    try {
        initialize()
        error("Expected duplicate initialization to fail")
    } catch (e: uniffi.InternalException) {
        check(e.message?.contains("already initialized") == true)
    }
}
testFunc()
