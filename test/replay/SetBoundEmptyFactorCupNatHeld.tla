---- MODULE SetBoundEmptyFactorCupNatHeld ----
\* {} \X (Nat \cup {1}) held in a state: the empty factor ends the enumeration before the union, which TLC 1.7.4
\* cannot enumerate.
EXTENDS Naturals
VARIABLE x
Init == x = ({} \X (Nat \cup {1}))
Next == x' = x
====
