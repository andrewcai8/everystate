---- MODULE CardinalityOverflowBesideEmpty ----
\* Cardinality of a product with an empty factor after SUBSET (1..31): TLC counts every factor (its
\* size()) and fails on the count of SUBSET (1..31), past an int, before it multiplies by 0. 0.4.1 and ff01563
\* answered 0 (the review's P12d).
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME Cardinality((SUBSET (1..31)) \X {}) = 0
====
