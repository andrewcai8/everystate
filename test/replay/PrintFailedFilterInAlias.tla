---- MODULE PrintFailedFilterInAlias ----
\* An ALIAS holding SUBSET (SUBSET F), F a filter that runs a command and fails: the command runs once for each
\* state of the behaviour (ff01563 ran it twice for each).
EXTENDS Naturals, TLC, IOUtils
VARIABLE x
Init == x = 0
Next == x = 0 /\ x' = 1
Inv == x # 1
Alias == [x |-> x, y |-> SUBSET (SUBSET {a \in SUBSET {1} : IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0 /\ 1 = "boom"})]
====
