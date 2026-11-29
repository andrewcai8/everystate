---- MODULE JavaTimeInit ----
\* An initial state that reads the clock. The second step waits until the clock has passed what Init
\* read, so evaluating Init again after the search gives another state.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE clock, step
RECURSIVE Waited(_)
Waited(n) == IF JavaTime > clock THEN TRUE ELSE IF n > 5000 THEN FALSE ELSE Cardinality({k \in 1..20000 : k % 7 = n % 7}) > 0 /\ Waited(n + 1)
Init == clock = JavaTime /\ step = 0
Next ==
  \/ step = 0 /\ step' = 1 /\ clock' = clock
  \/ step = 1 /\ Waited(0) /\ step' = 2 /\ clock' = clock
Inv == step < 2
====
