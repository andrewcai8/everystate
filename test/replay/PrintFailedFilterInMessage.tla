---- MODULE PrintFailedFilterInMessage ----
\* The message of a failed equality prints SUBSET (SUBSET F) with F a filter that prints and fails: F is
\* evaluated once, and the sets around it print as written without evaluating it again (ff01563 evaluated it
\* once per level of SUBSET, as TLC's print does).
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME 1 = SUBSET (SUBSET {a \in SUBSET {1} : PrintT("ONCE") /\ 1 = "boom"})
====
