---- MODULE ExceptInv ----
EXTENDS Integers
VARIABLE f
Init == f = [i \in 1..2 |-> 0]
Next == UNCHANGED f
Inv == [f EXCEPT !["p"] = 1] # f
====
