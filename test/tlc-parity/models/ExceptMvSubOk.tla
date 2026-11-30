---- MODULE ExceptMvSubOk ----
EXTENDS Integers, TLC
CONSTANT m
VARIABLES f, g

Init == f = [i \in SUBSET {1} |-> 0] /\ g = 0
Next == \E self \in SUBSET {1} : g' = [f EXCEPT ![self] = 1][{1}] /\ f' = f
Inv == g \in 0..1
====
