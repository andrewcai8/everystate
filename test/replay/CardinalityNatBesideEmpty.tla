---- MODULE CardinalityNatBesideEmpty ----
\* As CardinalityOverflowBesideEmpty, Nat beside the empty factor: TLC cannot count Nat and fails.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME Cardinality({} \X Nat) = 0
====
