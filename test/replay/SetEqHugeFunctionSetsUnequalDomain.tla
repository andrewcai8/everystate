---- MODULE SetEqHugeFunctionSetsUnequalDomain ----
\* Two sets of 2^20 and 2^21 functions: TLC 1.7.4 (SetOfFcnsValue.equals) compares the domains, then the ranges,
\* and answers FALSE without building either set.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ~([1..20 -> BOOLEAN] = [1..21 -> BOOLEAN])
====
