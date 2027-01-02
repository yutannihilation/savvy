test_that("error handling works", {
  # check if Rust objects are dropped properly
  expect_output(
    expect_error(
      safe_stop(),
      "This is an error from inside unwind_protect\\(\\)!"
    ),
    "Foo is Dropped!"
  )
  expect_equal(get_foo_value(), 0L) # drop is properly done

  expect_output(
    expect_warning(safe_warn(), "foo"),
    "Foo is Dropped!"
  )
  expect_equal(get_foo_value(), 0L) # drop is properly done

  withr::with_options(
    list(warn = 2),
    expect_output(
      expect_error(safe_warn(), "\\(converted from warning\\) foo"),
      "Foo is Dropped!"
    )
  )
  expect_equal(get_foo_value(), 0L) # drop is properly done

  expect_error(raise_error(), "This is my custom error")

  expect_output(
    expect_error(
      safe_set_dim_mismatch(),
      "dims \\[product 6\\] do not match the length of object \\[5\\]"
    ),
    "Foo is Dropped!"
  )
  expect_equal(get_foo_value(), 0L) # drop is properly done

  expect_output(
    expect_error(safe_set_dim_overflow(), "out of range"),
    "Foo is Dropped!"
  )
  expect_equal(get_foo_value(), 0L) # drop is properly done
})
