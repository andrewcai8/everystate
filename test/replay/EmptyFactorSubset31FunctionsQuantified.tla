---- MODULE EmptyFactorSubset31FunctionsQuantified ----
\* As EmptyFactorSubset31Functions, enumerated by a quantifier.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in [SUBSET (1..31) -> {}] : TRUE
====
