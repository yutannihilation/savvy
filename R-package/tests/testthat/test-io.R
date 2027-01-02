test_that("r_print!() and r_println!() work", {
  expect_equal(capture.output(print_empty()), character(0))
  expect_equal(capture.output(println_empty()), "")
  expect_equal(capture.output(print_lines()), c("first", "second"))
  expect_equal(capture.output(print_in_match(0L)), character(0))
  expect_equal(capture.output(print_in_match(1L)), "")
})

test_that("r_eprint!() and r_eprintln!() work", {
  expect_equal(capture.output(eprint_empty(), type = "message"), character(0))
  expect_equal(capture.output(eprintln_empty(), type = "message"), "")
  expect_equal(capture.output(eprint_lines(), type = "message"), c("first", "second"))
  expect_equal(capture.output(print_in_match(2L), type = "message"), character(0))
  expect_equal(capture.output(print_in_match(3L), type = "message"), "")
})
