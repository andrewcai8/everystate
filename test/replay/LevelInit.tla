---- MODULE LevelInit ----
\* An initial state that reads TLCGet("level"): a rebuilt trace must read what the search read.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = TLCGet("level")
Next == x < 3 /\ x' = x + 1
Inv == x < 3
====
