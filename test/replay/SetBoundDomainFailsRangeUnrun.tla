---- MODULE SetBoundDomainFailsRangeUnrun ----
\* As SetBoundDomainFailsRangeUnseen, with a range that runs a command: it never runs.
\* (TLC 1.7.4 has no IOUtils: SetBoundDomainFailsRangeUnseen is this case as TLC runs it.)
EXTENDS Naturals, TLC, IOUtils
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
Inv == x = 0 \/ ([{e \in SUBSET {1} : 1 = "dom_boom"} -> {e \in SUBSET {1} : IOExec(<<"sh", "-c", "echo leak >> side.log">>).exitValue = 0}] = {})
====
