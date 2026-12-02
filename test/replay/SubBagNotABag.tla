---- MODULE SubBagNotABag ----
\* SubBag of a function with a count of 0, which is no bag: TLC 1.7.4 evaluates Bags.tla's SubBag, whose RSB is
\* defined on the functions from part of DOMAIN B to 1..Biggest, and fails applying it to B ("In applying the
\* function ... the first argument is: [a |-> 0, b |-> 2] which is not in its domain."). e176b1f, ba2df21 and c3a504a
\* answered, taking the 0 as no copies.
EXTENDS Naturals, Bags, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(SubBag([a |-> 0, b |-> 2])) = 1
====
