---- MODULE ReadBeforeWrite ----
\* Init reads a file that a later step writes (the runner writes [1] to data.json before each run).
EXTENDS Naturals, Json
VARIABLE x, step
Init == x = JsonDeserialize("data.json") /\ step = 0
Next ==
  \/ (step = 0 /\ step' = 1 /\ x' = x)
  \/ (step = 1 /\ JsonSerialize("data.json", <<99>>) /\ step' = 2 /\ x' = x)
  \/ (step = 2 /\ step' = 3 /\ x' = x)
Inv == step < 3
====
