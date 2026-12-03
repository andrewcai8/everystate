---- MODULE SetEqSameRecordSetNat ----
\* LET S == [a : Nat] IN S = S: TLC 1.7.4's SetOfRcdsValue.equals has no test of identity; it asks whether S is
\* empty, which enumerates Nat, and fails. c3a504a answered TRUE (the same value).
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == [a : Nat] IN S = S
====
