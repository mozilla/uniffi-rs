/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

import kotlinx.serialization.*
import kotlinx.serialization.json.*
import kotlin.reflect.typeOf
import uniffi.codable_test.*

val simpleRecord = SimpleRecord(
    string = "Test",
    boolean = true,
    integer = 1,
    floatVar = 1.1,
    vec = listOf(true),
)

val jsonSimpleRecord = Json.encodeToString(simpleRecord)
val deserializedSimpleRecord = Json.decodeFromString<SimpleRecord>(jsonSimpleRecord)
assert(deserializedSimpleRecord.string == "Test")
assert(deserializedSimpleRecord.boolean)
assert(deserializedSimpleRecord.integer == 1)
assert(deserializedSimpleRecord.floatVar == 1.1)
assert(deserializedSimpleRecord.vec == listOf(true))

// MultiLayerRecord
val multilayer = MultiLayerRecord(
    simpleEnum = SimpleEnum.ONE,
    reprU8 = ReprU8.TWO,
    simpleRecord = simpleRecord,
)

val jsonMultiLayerRecord = Json.encodeToString(multilayer)
val deserializedMultiLayerRecord = Json.decodeFromString<MultiLayerRecord>(jsonMultiLayerRecord)
assert(deserializedMultiLayerRecord.simpleEnum == SimpleEnum.ONE)
assert(deserializedMultiLayerRecord.reprU8 == ReprU8.TWO)
assert(deserializedMultiLayerRecord.simpleRecord == simpleRecord)

// RecordWithOptionals
val optionals = RecordWithOptionals(
    string = null,
    boolean = null,
    integer = null,
    floatVar = null,
    vec = listOf("A", "B"),
)

val implicitNulls = Json { explicitNulls = false }
val jsonRecordWithOptionals = implicitNulls.encodeToString(optionals)
assert(jsonRecordWithOptionals == """{"vec":["A","B"]}""")

// ComplexEnum
// Variants are named after their Kotlin class, like "ComplexEnum.String".
// There's no way to choose that name yet: https://github.com/mozilla/uniffi-rs/issues/3106
val withClassDiscriminator = Json { classDiscriminator = "#class" }
val complexEnum = ComplexEnum.String("test")
val jsonComplexEnum = withClassDiscriminator.encodeToString<ComplexEnum>(complexEnum)
val deserializedComplexEnum = withClassDiscriminator.decodeFromString<ComplexEnum>(jsonComplexEnum)
assert(deserializedComplexEnum == ComplexEnum.String("test"))

// Tree: recursive through `Box`
val tree: Tree = Tree.Node(
    left = Tree.Leaf(1),
    right = Tree.Node(left = Tree.Leaf(2), right = Tree.Leaf(3)),
)
val jsonTree = Json.encodeToString<Tree>(tree)
assert(Json.decodeFromString<Tree>(jsonTree) == tree)

// RecordWithSet
val recordWithSet = RecordWithSet(set = setOf("a", "b"))
assert(Json.decodeFromString<RecordWithSet>(Json.encodeToString(recordWithSet)) == recordWithSet)

// Types that can't be serialized aren't annotated.
assert(serializerOrNull(typeOf<Mixed>()) == null)
assert(serializerOrNull(typeOf<Mixed.Plain>()) == null)
assert(serializerOrNull(typeOf<RecordWithTime>()) == null)
assert(serializerOrNull(typeOf<RecordWithGuid>()) == null)

// SimpleError: Exceptions are not serializable in Kotlin
// val simpleException = SimpleException.OsException()
// val jsonSimpleException = Json.encodeToString(simpleException)
// val deserializedSimpleException = Json.decodeFromString<SimpleException>(jsonSimpleException)
// assert(deserializedSimpleException == SimpleException.OsException())
