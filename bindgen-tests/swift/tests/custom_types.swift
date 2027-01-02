/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

import uniffi_bindgen_tests

// CustomType1 doesn't have any Swift custom type associated with it
assert(roundtripCustomType1(custom1: 100) == 100)

// CustomType2 is a dict in swift.  See `uniffi.toml` for the configuration that does this.
assert(roundtripCustomType2(custom2: ["value": 200]) == ["value": 200])

let i = CustomTypeInterface(value: 67)
assert(roundtripCustomType3(custom3: i).getValue() == 67)


assert(roundtripCustomType1Opt(custom1: 100) == 100)
assert(roundtripCustomType2Opt(custom2: ["value": 200]) == ["value": 200])
assert(roundtripCustomType3Opt(custom3: i)?.getValue() == 67)
assert(roundtripCustomType4Opt(custom4: 67) == 67)
assert(roundtripCustomType5Opt(custom5: 67) == 67)
assert(roundtripCustomType6Opt(custom6: 67) == 67)

assert(roundtripCustomType1Opt(custom1: nil) == nil)
assert(roundtripCustomType2Opt(custom2: nil) == nil)
assert(roundtripCustomType3Opt(custom3: nil) == nil)
assert(roundtripCustomType4Opt(custom4: nil) == nil)
assert(roundtripCustomType5Opt(custom5: nil) == nil)
assert(roundtripCustomType6Opt(custom6: nil) == nil)

assert(try! tryRoundtripCustomType1(custom1: 100) == 100)
do {
    let _ = try tryRoundtripCustomType1(custom1: 20000)
} catch CustomTypeError.Overflow {
    // Expected
}
