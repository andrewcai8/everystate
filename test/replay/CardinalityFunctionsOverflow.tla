---- MODULE CardinalityFunctionsOverflow ----
\* As CardinalityOverflowBesideEmpty, the functions on an empty domain into SUBSET (1..31): TLC counts the
\* range too, and fails.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME Cardinality([{} -> SUBSET (1..31)]) = 1
====
