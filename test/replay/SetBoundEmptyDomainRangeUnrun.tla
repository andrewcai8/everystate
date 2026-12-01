---- MODULE SetBoundEmptyDomainRangeUnrun ----
\* As SetBoundEmptyDomainRangeUnseen, with a range that runs a command: it never runs (side.log stays empty).
\* (TLC 1.7.4 has no IOUtils: SetBoundEmptyDomainRangeUnseen is this case as TLC runs it.)
EXTENDS Naturals, TLC, IOUtils
VARIABLE x
Init == x = 0
Next == x' = x
Inv == [{} -> {e \in SUBSET {1} : IOExec(<<"sh", "-c", "echo leak >> side.log">>).exitValue = 0}] = {<<>>}
====
