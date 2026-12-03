---- MODULE SetBoundSubBagUnder ----
\* SubBag of [a |-> 999, b |-> 999]: 1,000,000 subbags, as many as TLC 1.7.4 builds (Bags.tla's SubBag), so it
\* answers.
EXTENDS Naturals, Bags, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(SubBag([a |-> 999, b |-> 999])) = 1000000
====
