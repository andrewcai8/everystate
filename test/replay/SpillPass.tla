---- MODULE SpillPass ----
\* No violation, with enough states that a small -frontier-mb spills the frontier to disk.
EXTENDS Naturals
VARIABLE x, y, z, pad
Init == x \in 0..9 /\ y = 0 /\ z = 0 /\ pad = [i \in 1..30 |-> i]
Next ==
  \/ (y < 4 /\ x' \in {x, (x + 1) % 10} /\ y' = y + 1 /\ z' \in 0..2 /\ pad' = [pad EXCEPT ![x + 1] = y + z])
  \/ (y = 4 /\ x' = x /\ y' = 4 /\ z' = z /\ pad' = pad)
Inv == y <= 4
====
