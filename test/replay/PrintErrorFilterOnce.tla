---- MODULE PrintErrorFilterOnce ----
\* ToString of SUBSET F, whose predicate prints and then fails: the print fails, and the predicate ran once.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString(SUBSET {x \in SUBSET {1} : PrintT("ONCE") /\ 1 = "boom"})>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
