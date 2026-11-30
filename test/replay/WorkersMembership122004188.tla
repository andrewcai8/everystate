---- MODULE WorkersMembership122004188 ----
\* replay-fuzz --seed 122 --from 3822 --n 1: membership in a lazy set held in a state, which TLC fails on. With
\* workers, which serialize the state and read it back, it must fail as with one worker (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
Init == x \in 0..0 /\ y = IF x = 0 THEN (({0, 1} \X {0})) \ ([{0, 1} -> {0, 1}]) ELSE {}
Next ==
  \/ /\ x = 0 /\ ({} \in y \/ TRUE) /\ x' = 1 /\ y' = {}
  \/ /\ x = 1 /\ \E e \in y : TRUE /\ x' = 2 /\ y' = y
  \/ /\ x = 2 /\ TRUE /\ x' = 3 /\ y' = {}
  \/ /\ x = 3 /\ UNCHANGED <<x, y>>
Inv == (TRUE) /\ (x # 3)
====
