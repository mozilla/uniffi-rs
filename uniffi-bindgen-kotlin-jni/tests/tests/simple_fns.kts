import uniffi.uniffi_bindgen_tests.*

// test that we can successfully call a function across the FFI
testFunc()

// test functions throwing errors
try {
    testUnexpectedErrorFunc()
    throw RuntimeException("Expected uniffi.InternalException")
} catch (e: uniffi.InternalException) {
    assert(e.toString().contains("test panic"))
    // Expected
}
