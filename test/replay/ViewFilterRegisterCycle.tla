---- MODULE ViewFilterRegisterCycle ----
EXTENDS Naturals, TLC, TLCExt
VARIABLES x, y
View == x
Init ==
  /\ x = 0
  /\ y = {s \in SUBSET {1} : TLCSet(1, 99) /\ TRUE}
Next == x' = (x + 1) % 3 /\ y' = y
Inv == x = 2 => TLCGetOrDefault(1, 0) = 0
====
