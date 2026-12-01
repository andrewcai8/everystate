---- MODULE SetBoundUnionDistinct ----
\* UNION of 1,002 sets with 1,001 elements each, 1,002 distinct: TLC 1.7.4 (UnionValue.union) adds an element only
\* if it is not there yet, so the 1,003,002 elements with duplicates are no set of more than 1,000,000.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(UNION { {i \in 1..1002 : i # k} : k \in 1..1002 }) = 1002
====
