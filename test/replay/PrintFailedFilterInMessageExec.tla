---- MODULE PrintFailedFilterInMessageExec ----
\* As PrintFailedFilterInMessage, F runs a command: it runs once (ff01563 ran it twice).
EXTENDS Naturals, TLC, IOUtils
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME 1 = SUBSET (SUBSET {a \in SUBSET {1} : IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0 /\ 1 = "boom"})
====
