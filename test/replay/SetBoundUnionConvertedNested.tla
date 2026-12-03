---- MODULE SetBoundUnionConvertedNested ----
\* A lazy UNION counted (UnionValue.size converts it), then inside a larger UNION: TLC 1.7.4 enumerates the converted
\* one as its 300,001 distinct elements (elements(): `return this.realSet.elements();`), so the larger one holds
\* 800,002 and answers. c3a504a failed.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET U == UNION {1..300000, 2..300001}
       IN Cardinality(U) = 300001 /\ Cardinality(UNION {U, 500000..1000000}) = 800002
====
