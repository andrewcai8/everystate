---- MODULE ViewFilterFalsePass ----
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init ==
  /\ x = 0
  /\ y = {s \in SUBSET {1} : TLCGet("level") = 1}
Next == x' = (x + 1) % 3 /\ y' = y
Inv == x = 2 => y = {{}, {1}}
====
