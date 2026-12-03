---- MODULE SetBoundUnionFilterCounted ----
\* UNION of a filter of SUBSET (1..18), counted: TLC 1.7.4 keeps the filter of a set it cannot reduce lazy
\* (SetPredValue), so the UNION is lazy too and built with its duplicates; it fails. c3a504a answered.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(UNION {s \in SUBSET (1..18) : TRUE}) = 18
====
