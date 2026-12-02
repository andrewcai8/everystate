---- MODULE SetEqSameProductNat ----
\* LET S == {1} \X Nat IN S = S: TLC 1.7.4's SetOfTuplesValue.equals asks whether S is empty, which enumerates
\* Nat, and fails. c3a504a answered TRUE.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == ({1} \X Nat) IN S = S
====
