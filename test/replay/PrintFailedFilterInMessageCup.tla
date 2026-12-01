---- MODULE PrintFailedFilterInMessageCup ----
\* As PrintFailedFilterInMessage, F in a union under SUBSET (0.4.1 and ff01563 printed twice).
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME 1 = SUBSET ({a \in SUBSET {1} : PrintT("ONCE") /\ 1 = "boom"} \cup {1})
====
