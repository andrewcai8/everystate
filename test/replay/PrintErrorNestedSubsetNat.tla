---- MODULE PrintErrorNestedSubsetNat ----
\* ToString of <<SUBSET Nat, F>> fails on SUBSET Nat; F, whose predicate calls ToString, is not evaluated.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString(<<SUBSET Nat, {x \in SUBSET {1} : ToString(x) # ""}>>)>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
