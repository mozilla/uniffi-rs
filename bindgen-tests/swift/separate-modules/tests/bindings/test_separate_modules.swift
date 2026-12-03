/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

// Each crate's bindings are their own module: the external types are named through the module
// that defines them, and this crate's functions through its own.
import SeparateModules
import SeparateModulesSource

let rec = SourceRecord(name: "rec", kind: .two)
assert(roundtripSourceRecord(rec: rec) == rec)
assert(SeparateModules.roundtripSourceEnum(en: SeparateModulesSource.SourceEnum.one) == .one)
assert(roundtripSourceEnumWithData(en: .value(value: 7)) == .value(value: 7))
assert(roundtripSourceInterface(interface: SourceInterface(value: 20)).getValue() == 20)
assert(roundtripSourceCustomType(custom: 100) == 100)

let consumer = ConsumerRecord(
    record: rec,
    maybeEnum: .one,
    records: [rec, SourceRecord(name: "other", kind: .one)],
    byName: ["empty": .empty, "value": .value(value: 3)],
    custom: 5
)
let back = roundtripConsumerRecord(rec: consumer)
assert(back.record == rec)
assert(back.maybeEnum == .one)
assert(back.records.count == 2)
assert(back.byName["value"] == .value(value: 3))
assert(back.custom == 5)

do {
    try failWithSourceError(message: nil)
    fatalError("should have thrown")
} catch SourceError.Oops {
}

do {
    try failWithSourceError(message: "hello")
    fatalError("should have thrown")
} catch SourceError.Message(let message) {
    assert(message == "hello")
}

// Implementing the other module's trait: this crate's initialization must initialize the other
// module's callback vtable (#2343) through its public `uniffiEnsure...Initialized`.
final class SwiftSourceTrait: SourceTrait {
    func name() -> String {
        "swift"
    }
}
assert(callSourceTrait(t: SwiftSourceTrait()) == "swift")
