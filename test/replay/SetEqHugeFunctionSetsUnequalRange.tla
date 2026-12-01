---- MODULE SetEqHugeFunctionSetsUnequalRange ----
\* As SetEqHugeFunctionSetsUnequalDomain, for two sets of 2^20 functions with unequal ranges.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ~([1..20 -> {1, 2}] = [1..20 -> {1, 3}])
====
