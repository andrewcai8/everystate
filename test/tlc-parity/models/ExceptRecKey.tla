---- MODULE ExceptRecKey ----
EXTENDS Integers, TLC
VARIABLE f

Init == f = [a |-> 0, b |-> 0]
Next == \E self \in 1..2 : f' = [f EXCEPT ![self] = 1]
Inv == f.a = 0
====
