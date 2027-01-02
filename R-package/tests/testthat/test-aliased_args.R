test_that("the same object cannot be passed twice if it's mutated or consumed", {
  msg <- "The same object cannot be passed to multiple arguments"

  x <- IntBag$new(3L)

  # &mut self and &T / &mut T / Option<&T> / Option<&mut T>
  expect_error(x$merge(x), msg)
  expect_error(x$swap(x), msg)
  expect_error(x$merge_optional(x), msg)
  expect_error(x$swap_optional(x), msg)

  # &self and T; self and &T
  expect_error(x$same_len_consume(x), msg)
  expect_error(x$consume_with_ref(x), msg)

  # bare functions: &T and &mut T; Option<&mut T> and Option<&mut T>
  expect_error(merge_int_bag(x, x), msg)
  expect_error(swap_optional_int_bags(x, x), msg)

  # x is neither modified nor consumed by the calls above
  expect_equal(x$len(), 3L)

  # T and T
  v <- Value$new(1L)
  expect_error(v$pair(v), msg)
  expect_error(new_value_pair(v, v), msg)
  expect_equal(v$get(), 1L)

  # zero-sized struct: same object is rejected, distinct objects are allowed
  e1 <- EmptyBag$new()
  e2 <- EmptyBag$new()
  expect_no_error(e1$merge(e2))
  expect_error(e1$merge(e1), msg)
})

test_that("passing objects is not rejected when it's safe", {
  x <- IntBag$new(3L)
  y <- IntBag$new(2L)

  # different objects
  x$swap(y)
  expect_equal(x$len(), 2L)
  expect_equal(y$len(), 3L)

  x$merge(y)
  expect_equal(x$len(), 5L)
  merge_int_bag(x, y)
  expect_equal(y$len(), 8L)
  expect_false(x$same_len_consume(y))

  # NULL (including passing NULL to both optional arguments)
  x$merge_optional(NULL)
  x$swap_optional(NULL)
  expect_no_error(swap_optional_int_bags(NULL, NULL))
  expect_equal(x$len(), 5L)

  # the same object, but all the arguments are &T
  expect_true(x$same_len(x))

  # enum
  expect_true(is_same_foo_enum(FooEnum$A, FooEnum$A))
})
