# it seems devtools::test() re-compiles the source code with DEBUG=true, so, at
# least on GitHub CI, this test should succeed. When this test is executed on
# local after the package is build with release profile, this fails.
test_that("panic doesn't crash R session", {
  skip_if_not(is_built_with_debug())

  msg <- capture.output(
    expect_error(must_panic(), "panic happened"),
    type = "message"
  )
  expect_true(any(grepl("panic occurred!", msg, fixed = TRUE)))
})

test_that("RUST_BACKTRACE=1 and RUST_BACKTRACE=full show full backtrace", {
  skip_if_not(is_built_with_debug())

  for (val in c("1", "full")) {
    msg <- withr::with_envvar(
      c(RUST_BACKTRACE = val),
      capture.output(
        expect_error(must_panic(), "panic happened"),
        type = "message"
      )
    )
    expect_true(any(grepl("panic occurred!", msg, fixed = TRUE)))
    expect_false(any(grepl("Run with `RUST_BACKTRACE=1`", msg, fixed = TRUE)))
  }
})

test_that("worker thread panic does not run savvy's R panic hook", {
  skip_if_not(is_built_with_debug())

  msg <- capture.output(
    expect_error(panic_on_worker_thread(), "worker thread panicked"),
    type = "message"
  )
  expect_false(any(grepl("panic occurred!", msg, fixed = TRUE)))
})

test_that("panic hook stays active after a re-entrant savvy call", {
  skip_if_not(is_built_with_debug())

  msg <- capture.output(
    expect_error(
      panic_after_reentrant_call(function() get_foo_value()),
      "panic happened"
    ),
    type = "message"
  )
  expect_true(any(grepl("panic occurred!", msg, fixed = TRUE)))
})
