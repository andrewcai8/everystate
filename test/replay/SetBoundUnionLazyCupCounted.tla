---- MODULE SetBoundUnionLazyCupCounted ----
\* UNION of SUBSET (1..18) \cup {{}}, counted: the \cup is lazy in TLC 1.7.4 (SetEnumValue.cup of a set it cannot
\* reduce is a SetCupValue), so the UNION is lazy and built with its duplicates; it fails. c3a504a answered.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(UNION ((SUBSET (1..18)) \cup {{}})) = 18
====
