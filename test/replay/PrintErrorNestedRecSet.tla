---- MODULE PrintErrorNestedRecSet ----
\* ToString of [a : Nat, b : F] fails on Nat; F, whose predicate calls ToString, is not evaluated.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString([a : Nat, b : {x \in SUBSET {1} : ToString(x) # ""}])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
