---- MODULE SetBoundEmptyDomainHugeRange ----
\* A set of functions on an empty domain whose range is a filter of SUBSET (1..25), compared: TLC 1.7.4 never
\* enumerates the range, and neither does this build (SetBoundEmptyDomainHugeRange.limit, .timeout).
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == [{} -> {e \in SUBSET (1..25) : TRUE}] = {<<>>}
====
