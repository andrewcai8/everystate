---- MODULE SetBoundRangeCounted ----
\* Cardinality of the Range of a function of 1,000,001 distinct values: TLC 1.7.4 builds {f[x] : x \in DOMAIN f} a
\* value at a time and fails at the 1,000,001st (after about half an hour), before it counts anything. c3a504a
\* answered.
EXTENDS Naturals, Functions, FiniteSets
VARIABLE x
F == [i \in 1..1000001 |-> i]
Init == x = 0
Next == x' = x
Inv == Cardinality(Range(F)) = 1000001
====
