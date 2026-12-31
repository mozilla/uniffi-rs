# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.

import unittest
from dataclasses import FrozenInstanceError

# Not a `*` import: the module exports a function named `hash`.
import regression_python_hash_keys as keys
from regression_python_hash_keys import (
    Empty,
    ExportedEq,
    ExportedEqEnum,
    ExportedEqHash,
    FrozenDefaultChild,
    FrozenDefaults,
    FrozenKeyError,
    FrozenObjectError,
    MutableShape,
    MutableSuperFieldRecord,
    Nested,
    ObjectField,
    ObjectShape,
    Point,
    RenamedPoint,
    RenamedShape,
    Shape,
    ShapeWithDefaults,
    SuperFieldEnum,
    SuperFieldError,
    SuperFieldRecord,
    WithList,
)


def all_shapes():
    return [
        Shape.NAMED(center=Point(x=1, y=2), radius=3),
        Shape.TUPLE(Point(x=1, y=2), 3),
        Shape.OTHER_TUPLE(Point(x=1, y=2), 3),
        Shape.UNIT(),
    ]


class TestRecordKeys(unittest.TestCase):
    def test_returned_map(self):
        self.assertEqual(keys.point_labels()[Point(x=1, y=2)], "start")

    def test_roundtrip(self):
        points = {Point(x=1, y=2): "a", Point(x=2, y=1): "b"}
        self.assertEqual(keys.roundtrip_point_map(points), points)
        self.assertEqual(keys.roundtrip_point_set(set(points)), set(points))
        self.assertEqual(keys.roundtrip_empty_set({Empty()}), {Empty()})

    def test_equal_records_have_equal_hashes(self):
        self.assertEqual(hash(Point(x=1, y=2)), hash(Point(x=1, y=2)))
        self.assertEqual(hash(Empty()), hash(Empty()))
        self.assertEqual(len({Point(x=1, y=2), Point(x=1, y=2), Point(x=2, y=1)}), 2)

    def test_frozen_record_equality_is_type_aware(self):
        empty = Empty()
        self.assertEqual(empty, Empty())
        self.assertNotEqual(empty, object())
        self.assertNotEqual(empty, 1)
        self.assertNotEqual(empty, "x")
        self.assertNotEqual(empty, None)
        self.assertEqual({empty: "present"}[Empty()], "present")
        with self.assertRaises(KeyError):
            _ = {empty: "present"}[object()]

        left = RenamedPoint(x=1)
        right = Point(x=1, y=2)
        self.assertNotEqual(left, right)
        self.assertNotEqual(right, left)
        with self.assertRaises(KeyError):
            _ = {left: "present"}[right]

        class DuckPoint:
            def __init__(self):
                self.x = 1
                self.y = 2

        self.assertNotEqual(Point(x=1, y=2), DuckPoint())

    def test_frozen_record_cannot_be_reassigned(self):
        point = Point(x=1, y=2)
        with self.assertRaises(FrozenInstanceError):
            point.x = 3
        with self.assertRaises(FrozenInstanceError):
            del point.x
        self.assertEqual(point, Point(x=1, y=2))

    def test_mutable_record_is_mutable_and_unhashable(self):
        value = WithList(items=[1])
        value.items.append(2)
        self.assertEqual(keys.roundtrip_with_list(value), value)
        with self.assertRaises(TypeError):
            hash(value)

    def test_frozen_names_use_original_rust_names(self):
        point = RenamedPoint(x=1)
        self.assertIsInstance(hash(point), int)
        self.assertEqual(keys.roundtrip_renamed_point(point), point)
        with self.assertRaises(FrozenInstanceError):
            point.x = 2
        shape = RenamedShape.TUPLE(1)
        self.assertIsInstance(hash(shape), int)
        self.assertEqual(keys.roundtrip_renamed_shape(shape), shape)
        with self.assertRaises(FrozenInstanceError):
            shape._values = ()

    def test_frozen_record_defaults(self):
        value = FrozenDefaults()
        self.assertEqual(value.answer, 42)
        self.assertEqual(value.child, FrozenDefaultChild(value=7))
        self.assertEqual(keys.roundtrip_frozen_defaults(value), value)
        with self.assertRaises(FrozenInstanceError):
            value.answer = 0


class TestEnumKeys(unittest.TestCase):
    def test_returned_set(self):
        self.assertEqual(keys.shapes(), set(all_shapes()))

    def test_roundtrip(self):
        shapes = {shape: i for i, shape in enumerate(all_shapes())}
        self.assertEqual(len(shapes), 4)
        self.assertEqual(keys.roundtrip_shape_map(shapes), shapes)

    def test_equal_variants_have_equal_hashes(self):
        for a, b in zip(all_shapes(), all_shapes()):
            self.assertEqual(a, b)
            self.assertEqual(hash(a), hash(b))

    def test_nested(self):
        nested = {Nested(shape=shape, label=label) for shape in all_shapes() for label in (None, "a")}
        self.assertEqual(len(nested), 8)
        self.assertEqual(keys.roundtrip_nested_set(nested), nested)

    def test_frozen_variants_cannot_be_reassigned(self):
        named = Shape.NAMED(center=Point(x=1, y=2), radius=3)
        with self.assertRaises(FrozenInstanceError):
            named.radius = 4
        with self.assertRaises(FrozenInstanceError):
            del named.radius
        tuple_variant = Shape.TUPLE(Point(x=1, y=2), 3)
        with self.assertRaises(FrozenInstanceError):
            tuple_variant._values = ()
        with self.assertRaises(FrozenInstanceError):
            del tuple_variant._values

    def test_mutable_enum_is_mutable_and_unhashable(self):
        value = MutableShape.TUPLE(1)
        value._values = (2,)
        self.assertEqual(keys.roundtrip_mutable_shape(value), MutableShape.TUPLE(2))
        with self.assertRaises(TypeError):
            hash(value)
        named = MutableShape.NAMED(radius=1)
        named.radius = 2
        self.assertEqual(named.radius, 2)
        with self.assertRaises(TypeError):
            hash(named)

    def test_frozen_error_variants_cannot_be_reassigned(self):
        with self.assertRaises(FrozenKeyError.Missing) as cm:
            keys.throw_frozen_key_error()
        error = cm.exception
        self.assertEqual(error.key, "key")
        self.assertIsInstance(hash(error), int)
        with self.assertRaises(FrozenInstanceError):
            error.key = "other"
        with self.assertRaises(FrozenInstanceError):
            del error.key
        tuple_error = FrozenKeyError.Tuple("message")
        self.assertEqual(tuple_error._0, "message")
        self.assertEqual(repr(tuple_error), "FrozenKeyError.Tuple('message')")
        with self.assertRaises(FrozenInstanceError):
            tuple_error._values = ()
        with self.assertRaises(FrozenInstanceError):
            del tuple_error._values

    def test_frozen_enum_defaults(self):
        value = ShapeWithDefaults.NAMED()
        self.assertEqual(value.radius, 1)
        self.assertEqual(keys.roundtrip_shape_with_defaults(value), value)
        self.assertEqual(hash(value), hash(ShapeWithDefaults.NAMED(radius=1)))
        with self.assertRaises(FrozenInstanceError):
            value.radius = 2


class TestExportedTraits(unittest.TestCase):
    def test_eq_and_hash(self):
        a = ExportedEqHash(id=1, note="a")
        b = ExportedEqHash(id=1, note="b")
        self.assertEqual(a, b)
        self.assertEqual(hash(a), hash(b))
        self.assertEqual(keys.roundtrip_exported_set({a}), {b})
        with self.assertRaises(FrozenInstanceError):
            a.note = "c"

    def test_eq_without_hash(self):
        # A field-based hash might not agree with the Rust `Eq`.
        for value in [ExportedEq(id=1), ExportedEqEnum.NAMED(id=1), ExportedEqEnum.TUPLE(1)]:
            with self.assertRaises(TypeError):
                hash(value)


class TestExportedHashFunction(unittest.TestCase):
    def test_hash_function(self):
        self.assertEqual(keys.hash(), "not the builtin")

    def test_other_shadowing_functions(self):
        for name in ["isinstance", "len", "map", "property", "repr", "str", "type"]:
            self.assertEqual(getattr(keys, name)(), "not the builtin")


class TestObjectNameShadowing(unittest.TestCase):
    def test_frozen_record_field_named_object(self):
        value = ObjectField(object=7)
        self.assertEqual(value.object, 7)
        self.assertEqual(value, ObjectField(object=7))
        self.assertEqual(hash(value), hash(ObjectField(object=7)))
        with self.assertRaises(FrozenInstanceError):
            value.object = 8

    def test_exported_object_function_does_not_break_frozen_constructors(self):
        self.assertEqual(keys.object(), "not the builtin type")
        self.assertEqual(ObjectField(object=8).object, 8)
        self.assertEqual(ObjectShape.NAMED(object=9).object, 9)
        self.assertEqual(ObjectShape.TUPLE(1)[0], 1)
        self.assertEqual(ObjectShape.TUPLE(1)._0, 1)
        with self.assertRaises(TypeError):
            ObjectShape.TUPLE()
        error = FrozenObjectError.Named(object="shadowed")
        self.assertEqual(error.object, "shadowed")


class TestSuperShadowing(unittest.TestCase):
    def test_field_renamed_super(self):
        record = SuperFieldRecord(super=1)
        self.assertEqual(record.super, 1)
        self.assertEqual(hash(record), hash(SuperFieldRecord(super=1)))
        with self.assertRaises(FrozenInstanceError):
            record.super = 2

        mutable = MutableSuperFieldRecord(super=2)
        self.assertEqual(mutable.super, 2)
        mutable.super = 3
        self.assertEqual(mutable.super, 3)

        enum = SuperFieldEnum.NAMED(super=4)
        self.assertEqual(enum.super, 4)
        self.assertEqual(hash(enum), hash(SuperFieldEnum.NAMED(super=4)))
        with self.assertRaises(FrozenInstanceError):
            enum.super = 5

        error = SuperFieldError.Named(super="named")
        self.assertEqual(error.super, "named")
        tuple_error = SuperFieldError.Tuple("tuple")
        self.assertEqual(tuple_error._0, "tuple")

    def test_exported_function_named_super(self):
        self.assertEqual(keys.super(), "not the builtin")
        self.assertEqual(Point(x=1, y=2), Point(x=1, y=2))
        self.assertEqual(WithList(items=[1]), WithList(items=[1]))
        self.assertEqual(MutableShape.NAMED(radius=1), MutableShape.NAMED(radius=1))
        self.assertEqual(MutableShape.TUPLE(1), MutableShape.TUPLE(1))
        self.assertEqual(FrozenKeyError.Tuple("message")._0, "message")
        self.assertEqual(FrozenObjectError.Named(object="shadowed").object, "shadowed")


if __name__ == "__main__":
    unittest.main()
