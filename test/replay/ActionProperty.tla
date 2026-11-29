---- MODULE ActionProperty ----
\* An action property violated after states that are no longer held.
EXTENDS Naturals
VARIABLE x, pad
Init == x = 0 /\ pad = [i \in 1..20 |-> i]
Next == x < 10 /\ x' = x + 1 /\ pad' = [pad EXCEPT ![(x % 20) + 1] = x]
ActProp == [][x' - x <= 0 \/ x < 5]_<<x, pad>>
====
