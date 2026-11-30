---- MODULE WorkersMembership122002154 ----
\* replay-fuzz --seed 122 --from 1788 --n 1: membership in a lazy set held in a state, which TLC fails on. With
\* workers, which serialize the state and read it back, it must fail as with one worker (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
Init == x \in 0..3 /\ y = IF x = 3 THEN (({0} \X {0})) \ ({}) ELSE {}
Next ==
  \/ /\ x = 3 /\ y # {} /\ x' = 4 /\ y' = y
  \/ /\ x = 4 /\ ~({0} \in y) /\ x' = 5 /\ y' = {}
  \/ /\ x < 3 /\ UNCHANGED <<x, y>>
  \/ /\ x = 5 /\ UNCHANGED <<x, y>>
Inv == (x = 3 => \A e \in y : TRUE) /\ (x # 5)
====
