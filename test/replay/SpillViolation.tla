---- MODULE SpillViolation ----
\* A violation after enough states that a small -frontier-mb spills the frontier to disk.
EXTENDS Naturals, Sequences
VARIABLE a, b, c, pad
Init == a \in 1..20 /\ b = 0 /\ c = 0 /\ pad = [i \in 1..40 |-> i]
Step1 == a' = (a % 20) + 1 /\ b' = b + 1 /\ c' \in {c, c + 1} /\ pad' = [pad EXCEPT ![a] = b]
Step2 == a' = a /\ b' = b + 1 /\ c' = c + 2 /\ pad' = [pad EXCEPT ![1] = c]
Next == b < 5 /\ (Step1 \/ Step2)
Inv == ~(b = 4 /\ c = 7 /\ a = 15)
====
