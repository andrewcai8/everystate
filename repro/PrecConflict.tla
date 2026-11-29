---- MODULE PrecConflict ----
\* TLC 1.7.4 accepts this: SANY puts SUBSET, UNION and DOMAIN at precedence 10-13, so `\cup` (8) ends the SUBSET operand.
\* `DOMAIN x + y` is the conflict (10-13 against 10).
EXTENDS Naturals
VARIABLE x
S == {1}
T == {2}
Init == x \in SUBSET S \cup T
Next == x' = x
====
