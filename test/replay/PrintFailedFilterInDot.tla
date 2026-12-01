---- MODULE PrintFailedFilterInDot ----
\* A state's SUBSET (SUBSET F), F a filter that runs a command and fails, left out of the VIEW and written to a
\* dot graph: the command runs once, the first time the graph prints F (0.4.1 ran it once for each state,
\* ff01563 twice for each).
EXTENDS Naturals, TLC, IOUtils
VARIABLES x, y
View == x
Init == x = 0 /\ y = SUBSET (SUBSET {a \in SUBSET {1} : IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0 /\ 1 = "boom"})
Next == x = 0 /\ x' = 1 /\ y' = y
====
