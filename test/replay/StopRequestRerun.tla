---- MODULE StopRequestRerun ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == IF x = 3 THEN TLCSet("exit", TRUE) /\ FALSE ELSE TRUE
====
