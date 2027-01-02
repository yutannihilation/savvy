test_that("argument name can match function name and internal identifiers", {
  x <- list(a = 1L, b = "two")
  expect_identical(args(x), x)
  expect_identical(args(args = x), x)

  # Error message still reports the original argument name, not the mangled one
  expect_error(args(1L), "`args`")

  expect_identical(args__(1L, 2L), 3L)
  expect_identical(args__(args = 10L, args_ = 20L), 30L)

  expect_identical(`in`(42L), 42L)
  expect_identical(`in`(`in` = 7L), 7L)

  expect_identical(
    conflict_internal_names(1L, 2L, 3L),
    6L
  )
  expect_identical(
    conflict_internal_names(
      orig_hook = 1L,
      result = 2L,
      savvy_conflict_internal_names_inner = 3L
    ),
    6L
  )

  s <- ArgConflictStruct$new()
  expect_identical(s$self_arg(10L, 5L), 15L)
  expect_identical(s$self_arg(self__ = 3L, self_arg = 4L), 7L)
})
