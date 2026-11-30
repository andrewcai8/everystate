---- MODULE ExceptIntKey ----
EXTENDS Integers, TLC
VARIABLE f

Init == f = [i \in {"p", "q"} |-> 0]
Next == \E self \in 1..2 : f' = [f EXCEPT ![self] = 1]
Inv == f["p"] = 0
====
