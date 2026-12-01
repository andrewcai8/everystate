---- MODULE SetEqFunctionSetsEmptyDomainUnequalRange ----
\* [{} -> {1}] = [{} -> {2}]: TLC 1.7.4 (SetOfFcnsValue.equals) compares the domains, then the ranges, with no test
\* of emptiness, so it answers FALSE, though each set is {<<>>}; 0.4.1 answered TRUE.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == x = 0 /\ (([{} -> {1}] = [{} -> {2}]))
====
