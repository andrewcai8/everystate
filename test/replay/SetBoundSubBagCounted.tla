---- MODULE SetBoundSubBagCounted ----
\* Cardinality of the 1,002,001 subbags of [a |-> 1000, b |-> 1000]: TLC 1.7.4 fails building them (Bags.tla's
\* SubBag). c3a504a answered.
EXTENDS Naturals, Bags, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(SubBag([a |-> 1000, b |-> 1000])) > 0
====
