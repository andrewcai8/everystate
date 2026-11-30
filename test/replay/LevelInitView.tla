---- MODULE LevelInitView ----
\* As LevelInit, under a VIEW that does not see x: a state rebuilt with another x has the same
\* fingerprint, so only the full state tells it from the one the search found.
EXTENDS Naturals, TLC
VARIABLE x, y
Init == x = TLCGet("level") /\ y = 0
Next == y < 3 /\ y' = y + 1 /\ x' = x
View == y
Inv == y < 3
====
