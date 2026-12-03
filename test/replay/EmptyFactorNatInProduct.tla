---- MODULE EmptyFactorNatInProduct ----
\* A product with an empty factor after Nat, inside another product a quantifier enumerates: TLC fails on Nat
\* (its enumerator takes each factor's first element in turn, and Nat has none it can take). ff01563 answered
\* from the empty factor without enumerating Nat.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in ((Nat \X {}) \X {1}) : TRUE
====
