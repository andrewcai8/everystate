---- MODULE ExceptStrKey ----
EXTENDS Integers, TLC
VARIABLE f

Init == f = [i \in 1..2 |-> 0]
Next == \E self \in {"p", "q"} : f' = [f EXCEPT ![self] = 1]
Inv == f[1] = 0
====
