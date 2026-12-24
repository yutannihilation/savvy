test_that("functions works", {
  x <- list(a = 1L, b = 2.0, c = "foo")
  expect_equal(do_call(list, x), x)
  expect_equal(do_call(function(...) list(...), x), x)

  # handle 0-length argument
  expect_equal(do_call(list, list()), list())

  expect_equal(call_with_args(list), x)
  expect_equal(call_with_args(function(...) list(...)), x)
})

test_that("an R error is protected from GC until it's returned to R", {
  with_gctorture <- function(expr) {
    gctorture(TRUE)
    on.exit(gctorture(FALSE))
    expr
  }

  # This doesn't use expect_error() because it's very slow under gctorture().
  # Repeat it because a GC-ed object can look valid by accident.
  f <- function() stop("boom")
  for (i in 1:5) {
    msg <- tryCatch(
      with_gctorture(call_and_alloc_on_error(f)),
      error = conditionMessage
    )
    expect_equal(msg, "boom")
  }
})

test_that("an R error can be ignored in Rust", {
  # Use a restart instead of stop(), because testthat detects an error before it
  # reaches Rust. Both are the same non-local jump for unwind_protect().
  f <- function() invokeRestart("jump")

  # This is more than the size of the protection stack (50000 by default), so
  # this fails if an ignored error leaves something on it.
  n <- withRestarts(count_call_errors(f, 60000L), jump = function() NULL)
  expect_equal(n, 60000L)
})
