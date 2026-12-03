---- MODULE SetEqFunctionSetsEmptyRangeUnequalDomain ----
\* [{1} -> {}] = [{2} -> {}]: FALSE in TLC 1.7.4, from the domains, though both sets are empty; 0.4.1 answered TRUE.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == x = 0 /\ (([{1} -> {}] = [{2} -> {}]))
====
