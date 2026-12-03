---- MODULE SetBoundIntervalCupEmptyInterval ----
\* As SetBoundIntervalCupEmpty, with an empty interval on the right.
EXTENDS Naturals
VARIABLE x
Init == x = ((1..1000001) \cup (2..1))
Next == x' = x
====
