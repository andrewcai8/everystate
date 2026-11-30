---- MODULE PrecConflict ----
\* SANY (TLC 1.7.4) reads SUBSET S \cup T as (SUBSET S) \cup T: SUBSET, UNION and DOMAIN span 10-13, so \cup (8)
\* ends the operand. (T holds a set, so the union does not mix sets with numbers, which everystate refuses.)
EXTENDS Naturals
VARIABLE x
S == {1}
T == {{2}}
Init == x \in SUBSET S \cup T
Next == x' = x
====
