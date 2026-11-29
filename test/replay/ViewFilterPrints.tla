---- MODULE ViewFilterPrints ----
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init ==
  /\ x = 0
  /\ y = {s \in SUBSET {1} : PrintT(<<"forced", s>>) /\ TRUE}
Next == x < 2 /\ x' = x + 1 /\ y' = y
Inv == x < 2
====
