---- MODULE EmptyFactorNatFunctionsInProduct ----
\* As EmptyFactorNatInProduct, a set of functions on Nat into the empty set: TLC fails on the domain it cannot
\* enumerate.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in ([Nat -> {}] \X {1}) : TRUE
====
