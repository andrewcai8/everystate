---- MODULE SetBoundEmptyFactorNatHeld ----
\* {} \X Nat held in a state: TLC 1.7.4 builds it to fingerprint the state, stops at the empty factor and never
\* enumerates Nat, so the state is {}.
EXTENDS Naturals
VARIABLE x
Init == x = ({} \X Nat)
Next == x' = x
====
