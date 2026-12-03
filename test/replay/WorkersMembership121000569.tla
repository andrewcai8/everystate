---- MODULE WorkersMembership121000569 ----
\* replay-fuzz --seed 121 --from 206 --n 1: membership in a lazy set held in a state, which TLC fails on. With
\* workers, which serialize the state and read it back, it must fail as with one worker (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
Init == x \in 0..1100 /\ y = IF x = 1100 THEN (({1, 2} \X {0})) \cup (({1, 2} \X {0})) ELSE {}
Next ==
  \/ /\ x = 1100 /\ (1 \in y \/ TRUE) /\ x' = 1101 /\ y' = y
  \/ /\ x < 1100 /\ UNCHANGED <<x, y>>
  \/ /\ x = 1101 /\ UNCHANGED <<x, y>>
Inv == (x = 1100 => Cardinality(y) >= 0) /\ (x # 1101)
====
