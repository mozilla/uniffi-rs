/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

import uniffi_bindgen_tests

let args = createLargeArgs()

assert(largeArgs(a: args.a, b: args.b, c: args.c, d: args.d, e: args.e, f: args.f) == args)
assert(args.a.largeArgs(b: args.b, c: args.c, d: args.d, e: args.e, f: args.f) == args)
assert(
    LargeArgsTestInterface().largeArgs(
        a: args.a, b: args.b, c: args.c, d: args.d, e: args.e, f: args.f) == args)
assert(
    largeArgsWithRef(
        a: args.a, b: args.b, c: args.c, d: args.d, e: args.e, f: args.f,
        interface: LargeArgsTestInterface()) == args)

final class CallbackImpl: TestLargeArgsCallbackInterface, @unchecked Sendable {
    func largeArgs(
        a: LargeRec, b: LargeRec, c: LargeRec, d: LargeRec, e: LargeRec, f: LargeRec
    ) -> NestedLargeRec {
        return NestedLargeRec(a: a, b: b, c: c, d: d, e: e, f: f)
    }
}

assert(
    invokeTestLargeArgsCallbackInterface(
        cbi: CallbackImpl(), a: args.a, b: args.b, c: args.c, d: args.d, e: args.e, f: args.f)
        == args)

final class AsyncCallbackImpl: TestAsyncLargeArgsCallbackInterface, @unchecked Sendable {
    func largeArgs(
        a: LargeRec, b: LargeRec, c: LargeRec, d: LargeRec, e: LargeRec, f: LargeRec
    ) async -> NestedLargeRec {
        return NestedLargeRec(a: a, b: b, c: c, d: d, e: e, f: f)
    }
}

let asyncResult = await asyncLargeArgs(
    a: args.a, b: args.b, c: args.c, d: args.d, e: args.e, f: args.f)
assert(asyncResult == args)
let asyncCallbackResult = await invokeTestAsyncLargeArgsCallbackInterface(
    cbi: AsyncCallbackImpl(), a: args.a, b: args.b, c: args.c, d: args.d, e: args.e, f: args.f)
assert(asyncCallbackResult == args)
