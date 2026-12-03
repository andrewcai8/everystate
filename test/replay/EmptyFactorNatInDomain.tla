---- MODULE EmptyFactorNatInDomain ----
\* As EmptyFactorNatInProduct, the product as the domain of a set of functions.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in [Nat \X {} -> {1}] : TRUE
====
