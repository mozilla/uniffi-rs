/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

import uniffi_bindgen_tests
// With `separate_modules_per_crate`, each crate's types are in a module of their own.
#if canImport(ext_types_renamed)
import ext_types_renamed
import uniffi_bindgen_tests_mid_types
#endif

assert(roundtripExtRecord(rec: ExternalRec(a: 42)) == ExternalRec(a: 42))

assert(roundtripExtEnum(en: ExternalEnum.two) == ExternalEnum.two)

let interface = ExternalInterface(value: 20)
assert(roundtripExtInterface(interface: interface).getValue() == 20)

assert(roundtripExtCustomType(custom: 100) == 100);

assert(
    roundtripExtNestedRec(rec: ExternalNestedRec(
        en: ExternalEnum.one,
        rec: ExternalRec(a: 67)
    )) == ExternalNestedRec(
        en: ExternalEnum.one,
        rec: ExternalRec(a: 67)
    )
)

// Unexpected errors are converted with the `From` impl from the crate that defines the remote error
struct UnexpectedFailure: Error {}

final class RemoteErrorCallbackImpl: TestRemoteErrorCallback {
    func getValue() throws -> UInt32 {
        throw UnexpectedFailure()
    }
}

do {
    _ = try invokeTestRemoteErrorCallbackGetValue(cbi: RemoteErrorCallbackImpl())
    fatalError("Expected RemoteError.Unexpected to be thrown")
} catch RemoteError.Unexpected(let reason) {
    assert(reason.contains("UnexpectedFailure"))
}

assert(roundtripExtRecordFromExtTypes(rec: ExternalRec(a: 42)) == ExternalRec(a: 42))
assert(
    roundtripExtNestedRecFromExtTypes(rec: ExternalNestedRec(
        en: ExternalEnum.one,
        rec: ExternalRec(a: 67)
    )) == ExternalNestedRec(
        en: ExternalEnum.one,
        rec: ExternalRec(a: 67)
    )
)

// Composite types that contain external types
let extEnums = [ExternalEnum.one, ExternalEnum.three]
assert(roundtripExtEnums(ens: extEnums) == extEnums)
assert(roundtripExtEnumsFromExtTypes(ens: extEnums) == extEnums)
let boolExtEnumMap = [true: ExternalEnum.one, false: ExternalEnum.two]
assert(roundtripBoolExtEnumMap(map: boolExtEnumMap) == boolExtEnumMap)
