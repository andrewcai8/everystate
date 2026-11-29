---- MODULE InitViolation ----
\* An initial state violates the invariant.
EXTENDS Naturals
VARIABLE x, y
Init == x \in 1..100 /\ y \in 1..50
Next == x' = x /\ y' = y
Inv == ~(x = 50 /\ y = 25)
====
