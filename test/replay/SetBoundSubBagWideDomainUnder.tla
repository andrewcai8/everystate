---- MODULE SetBoundSubBagWideDomainUnder ----
\* SubBag([a |-> 1, b |-> 1, c |-> 100]): RSB's domain holds [{a, b, c} -> 1..100], of 1,000,000 functions, as many
\* as TLC 1.7.4 builds, so it answers (408 subbags); with c |-> 101 it fails.
EXTENDS Naturals, Bags, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(SubBag([a |-> 1, b |-> 1, c |-> 100])) = 408
====
