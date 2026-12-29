# frozen_string_literal: true

# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at http://mozilla.org/MPL/2.0/.

require 'test/unit'
require 'keywords_ruby'

class TestKeywords < Test::Unit::TestCase
  include KeywordsRuby

  class Callback
    def next(start, _end)
      [start, _end]
    end

    def yield(start, _end)
      [start, _end]
    end
  end

  def test_function_and_method
    assert_equal 10, KeywordsRuby.def(10)
    assert_equal 20, KeywordObject.new.begin(20)
  end

  def test_record_enum_and_error
    record = KeywordRecord.new(_end: 30)
    assert_equal 30, KeywordsRuby.roundtrip_record(record)._end
    [KeywordEnum::CLASS, KeywordEnum::DEF].each do |variant|
      assert_equal variant, KeywordsRuby.roundtrip_enum(variant)
    end

    error = assert_raises(KeywordError::Begin) { KeywordsRuby.fail_with_keyword }
    assert_equal 42, error._class
  end

  def test_callback_interface
    callback = Callback.new
    assert_equal [1, 2], KeywordsRuby.call_callback(callback)
    assert_equal [3, 4], KeywordsRuby.call_async_callback(callback)
  end

  def test_foreign_trait
    callback = Callback.new
    assert_equal [5, 6], KeywordsRuby.call_trait(callback)
    assert_equal [7, 8], KeywordsRuby.call_async_trait(callback)
  end
end
