---- MODULE PrintErrorAfterNat ----
\* ToString of <<Nat \cup {1}, F>> fails on the first element; F, whose predicate prints, is not evaluated.
EXTENDS Naturals, TLC
ASSUME TLCSet(1, 0) /\ PrintT(ToString(<<Nat \cup {1}, {a \in SUBSET {1} : PrintT("AFTER_NAT") /\ TRUE}>>))
VARIABLE x
Init == x = 0
Next == x' = x
====
