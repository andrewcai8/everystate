---- MODULE ExceptMvTwoArg ----
EXTENDS Integers, TLC
CONSTANT m
VARIABLES f, g

Init == f = [i \in {1, 2}, j \in {"a"} |-> 0] /\ g = 0
Next == \E self \in {m} : g' = [f EXCEPT ![self] = 1][1, "a"] /\ f' = f
Inv == g \in 0..1
====
