---- MODULE LivenessLasso ----
\* A liveness counterexample with a loop, under weak and strong fairness.
EXTENDS Naturals
VARIABLE x, y, pad
Init == x \in 0..4 /\ y = 0 /\ pad = <<0, 0, 0>>
Inc == x < 6 /\ x' = x + 1 /\ y' \in {0, 1, 2} /\ pad' = [pad EXCEPT ![(x % 3) + 1] = y]
Loop == x = 6 /\ x' = 4 /\ y' = (y + 1) % 3 /\ pad' = [pad EXCEPT ![1] = y]
Next == Inc \/ Loop
Spec == Init /\ [][Next]_<<x, y, pad>> /\ WF_<<x, y, pad>>(Inc) /\ SF_<<x, y, pad>>(Loop)
Prop == <>(x = 6 /\ y = 2 /\ x = 0)
====
