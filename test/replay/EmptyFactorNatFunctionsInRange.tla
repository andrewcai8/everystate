---- MODULE EmptyFactorNatFunctionsInRange ----
\* As EmptyFactorNatFunctionsInProduct, the set of functions on Nat as the range of another.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in [{1} -> [Nat -> {}]] : TRUE
====
