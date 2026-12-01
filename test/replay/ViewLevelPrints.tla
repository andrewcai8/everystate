---- MODULE ViewLevelPrints ----
\* A VIEW reading TLCGet("level"): an initial state and a successor at depth 2 are fingerprinted at their own
\* levels (1 and 2), with one worker as with 3 (1a84482 fingerprinted a successor of a search that is not flat at
\* its parent's level, so the initial state and the first successor both read level 1 with one worker).
EXTENDS Naturals, TLC
VARIABLE x
View == IF PrintT(<<"VLVL=", x, TLCGet("level")>>) THEN <<x, TLCGet("level")>> ELSE x
Init == x = 0
Next == x < 2 /\ x' = x + 1
====
