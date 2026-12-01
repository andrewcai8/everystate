---- MODULE EnumerateEmptyDomainNat ----
\* The functions on an empty domain into Nat: TLC's enumerator requires the range to be enumerable, and fails.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in [{} -> Nat] : TRUE
====
