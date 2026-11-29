---- MODULE ViewFilterSetsRegister ----
EXTENDS Naturals, TLC
VARIABLES x, y
ASSUME TLCSet(1, 0)
View == x
Init ==
  /\ x = 0
  /\ y = {s \in SUBSET {1} : TLCSet(1, 99) /\ TRUE}
Next == x' = (x + 1) % 3 /\ y' = y
Inv == x = 2 => TLCGet(1) = 0
====
