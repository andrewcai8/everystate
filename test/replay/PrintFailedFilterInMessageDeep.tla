---- MODULE PrintFailedFilterInMessageDeep ----
\* As PrintFailedFilterInMessage, three levels of SUBSET (ff01563 printed three times).
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME 1 = SUBSET (SUBSET (SUBSET {a \in SUBSET {1} : PrintT("ONCE") /\ 1 = "boom"}))
====
