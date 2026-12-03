---- MODULE SetBoundEmptyFactorFailingFilter ----
\* A product of {} and a filter that fails, compared with {}: TLC 1.7.4 takes each factor's first element in turn and
\* stops at the empty one, so the filter is never evaluated and the invariant holds.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ({} \X {e \in SUBSET {1} : 1 = "boom"}) = {}
====
