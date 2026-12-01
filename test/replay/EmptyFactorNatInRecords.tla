---- MODULE EmptyFactorNatInRecords ----
\* As EmptyFactorNatInProduct, a set of records with a field in Nat before a field in the empty set.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in ([a : Nat, b : {}] \X {1}) : TRUE
====
