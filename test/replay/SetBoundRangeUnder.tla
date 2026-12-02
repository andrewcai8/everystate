---- MODULE SetBoundRangeUnder ----
\* Range of a function of 1,000,000 values, all 1: TLC 1.7.4 adds 1,000,000 values, as many as it builds, so it
\* answers (after about half an hour).
EXTENDS Naturals, Functions
VARIABLE x
F == [i \in 1..1000000 |-> 1]
Init == x = 0
Next == x' = x
Inv == Range(F) = {1}
====
