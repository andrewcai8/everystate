---- MODULE ExceptMissing ----
EXTENDS Integers, TLC
VARIABLE f

Init == f = [i \in 1..2 |-> 0]
Next == \E self \in 1..3 : f' = [f EXCEPT ![self] = 1]
Inv == f[1] \in 0..1
====
