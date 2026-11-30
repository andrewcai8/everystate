---- MODULE PrintLevelFilter ----
\* A small SUBSET of a set filter that reads the level, printed by PrintT in a step, by ToString in a step and in
\* the behaviour: the filter is evaluated where the print needs its elements, as TLC evaluates it.
EXTENDS Naturals, TLC
VARIABLES x, y, z
F == {e \in 1..3 : e < TLCGet("level")}
Init == x = 0 /\ y = {} /\ z = ""
Next == /\ x < 3
        /\ x' = x + 1
        /\ y' = SUBSET F
        /\ z' = ToString(SUBSET F)
        /\ PrintT(<<"step", x, SUBSET F>>)
Inv == x # 3
====
