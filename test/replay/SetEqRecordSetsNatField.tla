---- MODULE SetEqRecordSetsNatField ----
\* [a : Nat] = [a : Nat]: TLC 1.7.4 (SetOfRcdsValue.equals) asks first whether each is empty, which enumerates Nat,
\* and fails; 0.4.1 answered TRUE.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
Inv == x = 0 \/ ([a : Nat] = [a : Nat])
====
