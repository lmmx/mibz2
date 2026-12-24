"""Check the two existing kernels in the measured binaries."""

from oracle import driver, once

code = once(driver.harness("codegen.py"), "bwt::(laps|paired)::", "bwt::(legacy|forward)::")
exec(compile(code, "codegen.py", "exec"))
