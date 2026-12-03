---- MODULE SetEqProductsEmptyBeforeNat ----
\* ({} \X Nat) = ({} \X Nat): both are empty, found from their first factors, so TLC 1.7.4 answers TRUE without
\* enumerating Nat; 0.4.1 failed.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ({} \X Nat) = ({} \X Nat)
====
