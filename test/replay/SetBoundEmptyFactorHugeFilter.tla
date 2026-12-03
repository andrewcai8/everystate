---- MODULE SetBoundEmptyFactorHugeFilter ----
\* A product of {} and a filter of SUBSET (1..25), compared with {}: the filter is never enumerated
\* (SetBoundEmptyFactorHugeFilter.limit, .timeout).
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ({} \X {e \in SUBSET (1..25) : TRUE}) = {}
====
