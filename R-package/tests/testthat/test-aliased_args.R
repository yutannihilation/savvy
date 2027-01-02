test_that("the same object cannot be passed twice if it's mutated or consumed", {
  msg <- "The same object cannot be passed to multiple arguments"

  x <- IntBag$new(3L)

  # &mut self and &T
  expect_error(x$merge(x), msg)
  expect_error(x$merge_optional(x), msg)

  # &self and T
  expect_error(x$same_len_consume(x), msg)

  # &T and &mut T
  expect_error(merge_int_bag(x, x), msg)

  # x is neither modified nor consumed by the calls above
  expect_equal(x$len(), 3L)

  # T and T
  v <- Value$new(1L)
  expect_error(v$pair(v), msg)
  expect_error(new_value_pair(v, v), msg)
  expect_equal(v$get(), 1L)
})

test_that("passing objects is not rejected when it's safe", {
  x <- IntBag$new(3L)
  y <- IntBag$new(3L)

  # different objects
  x$merge(y)
  expect_equal(x$len(), 6L)
  merge_int_bag(x, y)
  expect_equal(y$len(), 9L)
  expect_false(x$same_len_consume(y))

  # NULL
  x$merge_optional(NULL)
  expect_equal(x$len(), 6L)

  # the same object, but all the arguments are &T
  expect_true(x$same_len(x))

  # enum
  expect_true(is_same_foo_enum(FooEnum$A, FooEnum$A))
})
