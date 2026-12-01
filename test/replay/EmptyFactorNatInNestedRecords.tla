---- MODULE EmptyFactorNatInNestedRecords ----
\* As EmptyFactorNatInRecords, inside another set of records.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in [p : [a : Nat, b : {}], q : {1}] : TRUE
====
