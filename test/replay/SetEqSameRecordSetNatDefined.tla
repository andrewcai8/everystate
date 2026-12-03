---- MODULE SetEqSameRecordSetNatDefined ----
\* S == [a : Nat], S = S: as SetEqSameRecordSetNat, with S a definition (evaluated once): TLC 1.7.4 fails.
EXTENDS Naturals
VARIABLE x
S == [a : Nat]
Init == x = 0
Next == x' = x
Inv == S = S
====
