/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

import kotlinx.coroutines.*
import uniffi.uniffi_bindgen_tests.*

val args = createLargeArgs()

assert(largeArgs(args.a, args.b, args.c, args.d, args.e, args.f) == args)
assert(args.a.largeArgs(args.b, args.c, args.d, args.e, args.f) == args)
assert(LargeArgsTestInterface().largeArgs(args.a, args.b, args.c, args.d, args.e, args.f) == args)
assert(largeArgsWithRef(args.a, args.b, args.c, args.d, args.e, args.f, LargeArgsTestInterface()) == args)

class CallbackImpl : TestLargeArgsCallbackInterface {
    override fun largeArgs(a: LargeRec, b: LargeRec, c: LargeRec, d: LargeRec, e: LargeRec, f: LargeRec): NestedLargeRec {
        return NestedLargeRec(a, b, c, d, e, f)
    }
}

assert(invokeTestLargeArgsCallbackInterface(CallbackImpl(), args.a, args.b, args.c, args.d, args.e, args.f) == args)

class AsyncCallbackImpl : TestAsyncLargeArgsCallbackInterface {
    override suspend fun largeArgs(a: LargeRec, b: LargeRec, c: LargeRec, d: LargeRec, e: LargeRec, f: LargeRec): NestedLargeRec {
        return NestedLargeRec(a, b, c, d, e, f)
    }
}

runBlocking {
    assert(asyncLargeArgs(args.a, args.b, args.c, args.d, args.e, args.f) == args)
    assert(invokeTestAsyncLargeArgsCallbackInterface(AsyncCallbackImpl(), args.a, args.b, args.c, args.d, args.e, args.f) == args)
}
