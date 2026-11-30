---- MODULE ReadBeforeWriteView ----
\* As ReadBeforeWrite, under a VIEW that does not see what was read.
EXTENDS Naturals, Json
VARIABLE x, step
Init == x = JsonDeserialize("data.json") /\ step = 0
Next ==
  \/ (step = 0 /\ step' = 1 /\ x' = x)
  \/ (step = 1 /\ JsonSerialize("data.json", <<99>>) /\ step' = 2 /\ x' = x)
  \/ (step = 2 /\ step' = 3 /\ x' = x)
View == step
Inv == step < 3
====
