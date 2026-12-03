---- MODULE PrintErrorFilterExecOnce ----
\* ToString of SUBSET F, whose predicate runs a command and then fails: the print fails, and the command ran once
\* (side.log).
EXTENDS Naturals, TLC, IOUtils
ASSUME PrintT(<<">>", ToString(SUBSET {x \in SUBSET {1} : IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0 /\ 1 = "boom"})>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
