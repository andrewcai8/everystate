---- MODULE WorkersMembership121004162 ----
\* replay-fuzz --seed 121 --from 3799 --n 1: membership in a lazy set held in a state, which TLC fails on. With
\* workers, which serialize the state and read it back, it must fail as with one worker (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
Init == x \in 0..3 /\ y = IF x = 3 THEN (((0..1) \X {0})) \cap (((0..1) \X {0})) ELSE {}
Next ==
  \/ /\ x = 3 /\ ({{}} \in y \/ TRUE) /\ x' = 4 /\ y' = y
  \/ /\ x = 4 /\ \E e \in y : TRUE /\ x' = 5 /\ y' = y
  \/ /\ x < 3 /\ UNCHANGED <<x, y>>
  \/ /\ x = 5 /\ UNCHANGED <<x, y>>
Inv == (x = 3 => Cardinality(y) >= 0) /\ (x # 5)
====
