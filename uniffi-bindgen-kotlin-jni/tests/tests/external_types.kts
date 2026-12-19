import uniffi.uniffi_bindgen_tests.*
import uniffi.ext_types_renamed.*

assert(roundtripExtRecord(ExternalRec(a=42.toUByte())) == ExternalRec(a=42.toUByte()))
assert(roundtripExtEnum(ExternalEnum.TWO) == ExternalEnum.TWO)

val extInterface = ExternalInterface(20u)
assert(roundtripExtInterface(extInterface).getValue() == 20u)

assert(roundtripExtCustomType(100uL) == 100uL)

// Unexpected errors are converted with the `From` impl from the crate that defines the remote error
class RemoteErrorCallbackImpl : TestRemoteErrorCallback {
    override fun getValue(): UInt {
        throw IllegalStateException("unexpected failure")
    }
}

try {
    invokeTestRemoteErrorCallbackGetValue(RemoteErrorCallbackImpl())
    throw RuntimeException("Expected RemoteException.Unexpected to be thrown")
} catch(e: RemoteException.Unexpected) {
    assert(e.reason.contains("unexpected failure"))
}
