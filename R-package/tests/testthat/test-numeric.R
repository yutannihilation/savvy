test_that("NumericSexp works", {
  # i32 to f64
  expect_equal(
    times_two_numeric_f64(c(1L, NA, 0L, -1L)),
    c(2L, NA, 0L, -2L)
  )

  # f64 to f64
  expect_equal(
    times_two_numeric_f64(c(1.1, NA, 0.0, -1.1, Inf, -Inf)),
    c(2.2, NA, 0.0, -2.2, Inf, -Inf)
  )

  # i32 to i32
  expect_equal(
    times_two_numeric_i32(c(1L, NA, 0L, -1L)),
    c(2L, NA, 0L, -2L)
  )

  # f64 to i32
  expect_equal(
    times_two_numeric_i32(c(1, NA, 0, -1)),
    c(2L, NA, 0L, -2L)
  )

  # error cases
  expect_error(times_two_numeric_i32(Inf)) # infinite
  expect_error(times_two_numeric_i32(2147483648)) # out of i32's range
  expect_error(times_two_numeric_i32(c(1.1, -1.1))) # not integer-ish
})

test_that("NumericSexp can handle 0-length vectors", {
  expect_equal(times_two_numeric_f64(integer(0L)), numeric(0L))
  expect_equal(times_two_numeric_f64(numeric(0L)), numeric(0L))
  expect_equal(times_two_numeric_i32(integer(0L)), integer(0L))
  expect_equal(times_two_numeric_i32(numeric(0L)), integer(0L))
})

test_that("NumericSexp works for usize conversions", {
  # i32 to usize
  expect_equal(
    usize_to_string(c(0L, 10L)),
    c("0", "10")
  )

  # f64 to usize
  expect_equal(
    # 2147483647 = .Machine$integer.max
    usize_to_string(c(0.0, 10.0, 2147483648.0, 9007199254740991)),
    c("0", "10", "2147483648", "9007199254740991")
  )

  # error cases
  expect_error(usize_to_string(NA_integer_))
  expect_error(usize_to_string(NA_real_))
  expect_error(usize_to_string(Inf))
  expect_error(usize_to_string(NaN))
  expect_error(usize_to_string(-1L))
  expect_error(usize_to_string(-1.0))
  expect_error(usize_to_string_scalar(9007199254740992.0))
})


test_that("NumericScalar works", {
  expect_equal(times_two_numeric_f64_scalar(1L), 2)
  expect_equal(times_two_numeric_f64_scalar(1), 2)
  expect_equal(times_two_numeric_f64_scalar(Inf), Inf)
  expect_error(times_two_numeric_f64_scalar(c(1, 2)))
  expect_error(times_two_numeric_f64_scalar(NA_integer_))
  expect_error(times_two_numeric_f64_scalar(NA_real_))
  expect_error(times_two_numeric_f64_scalar("1"))

  expect_equal(times_two_numeric_i32_scalar(1L), 2L)
  expect_equal(times_two_numeric_i32_scalar(1), 2L)
  expect_error(times_two_numeric_i32_scalar(NA_integer_))
  expect_error(times_two_numeric_i32_scalar(NA_real_))
  expect_error(times_two_numeric_i32_scalar(Inf)) # infinite
  expect_error(times_two_numeric_i32_scalar(2147483648)) # out of i32's range
  expect_error(times_two_numeric_i32_scalar(1.1)) # not integer-ish
})

test_that("NumericScalar works for usize conversions", {
  # i32 to usize
  expect_equal(usize_to_string_scalar(0L), "0")
  expect_equal(usize_to_string_scalar(10L), "10")

  # f64 to usize
  expect_equal(usize_to_string_scalar(0.0), "0")
  expect_equal(usize_to_string_scalar(10.0), "10")
  # 2147483647 = .Machine$integer.max
  expect_equal(usize_to_string_scalar(2147483648.0), "2147483648")
  expect_equal(usize_to_string_scalar(9007199254740991), "9007199254740991")

  # error cases
  expect_error(usize_to_string_scalar(NA_integer_))
  expect_error(usize_to_string_scalar(NA_real_))
  expect_error(usize_to_string_scalar(Inf))
  expect_error(usize_to_string_scalar(NaN))
  expect_error(usize_to_string_scalar(-1L))
  expect_error(usize_to_string_scalar(-1.0))
  expect_error(usize_to_string_scalar(9007199254740992.0))
})

test_that("real to i32/usize rounds integer-ish values (#482)", {
  # Values within tolerance (0.01) of an integer should be rounded, not truncated
  # toward zero. Note that (0.1 + 0.7) * 10 is 7.999999999999999 in IEEE 754.
  x <- c((0.1 + 0.7) * 10, 2.999, -0.995, 3.0000000001)
  expect_equal(times_two_numeric_i32(x), c(16L, 6L, -2L, 6L))

  # Lower bound of R's integer is -2147483647 (i32::MIN + 1), because i32::MIN
  # (-2147483648) is reserved for NA_integer_.
  expect_equal(identity_numeric_i32(-2147483647.0), -2147483647L)
  expect_error(identity_numeric_i32(-2147483647.001))
  expect_error(times_two_numeric_i32(-2147483648.0))

  # Same rounding behavior for f64 to usize conversion.
  expect_equal(usize_to_string(c(2.999, 10.0000000001)), c("3", "10"))
})

test_that("is_numeric() rejects logical (#387)", {
  expect_true(is_numeric(0))
  expect_true(is_numeric(NA_real_))
  expect_true(is_numeric(0L))
  expect_true(is_numeric(NA_integer_))

  expect_false(is_numeric(NA))
  expect_false(is_numeric(NA_character_))
})
