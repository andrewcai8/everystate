---- MODULE PrintErrorNestedFcnSet ----
\* ToString of [Nat -> F] fails on Nat before F, whose predicate calls ToString, is evaluated.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString([Nat -> {x \in SUBSET {1} : ToString(x) # ""}])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
