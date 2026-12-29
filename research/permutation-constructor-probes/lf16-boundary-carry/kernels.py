"""Retain fingerprints of executable code paths in each price, using the prior audit."""

from build import harness, once

source = harness("codegen.py")
code = once(source, "bwt::(laps|paired)::", "bwt::(pages|laps|paired)::")
code = once(
    code, '"movzwl",', '"movzwl", "paddw", "movdqu", "movups", "punpcklwd", "movzwq", "pshuflw",'
)
exec(compile(code, "codegen.py", "exec"))
