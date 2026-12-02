---- MODULE SetBoundSubBagHeld ----
\* SubBag of a bag with two elements of 1,000 copies each, held: TLC 1.7.4 evaluates SubBag's definition in Bags.tla
\* (the one operator of the module it does not override), whose comprehensions and unions it builds a ValueVec at a
\* time, the last of them every subbag: 1,002,001, so it fails. c3a504a answered.
EXTENDS Naturals, Bags
VARIABLE x
Init == x = SubBag([a |-> 1000, b |-> 1000])
Next == x' = x
====
