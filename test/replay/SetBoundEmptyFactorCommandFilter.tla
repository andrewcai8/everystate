---- MODULE SetBoundEmptyFactorCommandFilter ----
\* As SetBoundEmptyFactorFailingFilter, with a filter that runs a command: it never runs.
\* (TLC 1.7.4 has no IOUtils: SetBoundEmptyFactorPrintingFilter is this case as TLC runs it.)
EXTENDS Naturals, TLC, IOUtils
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ({} \X {e \in SUBSET {1} : IOExec(<<"sh", "-c", "echo leak >> side.log">>).exitValue = 0}) = {}
====
