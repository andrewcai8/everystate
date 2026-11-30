---- MODULE ViewIntervalHuge ----
\* The VIEW leaves out y, an interval of ten billion numbers: nothing may walk through it.
EXTENDS Naturals
VARIABLES x, y

Init == x = 0 /\ y = 1..10000000000
Next == x < 3 /\ x' = x + 1 /\ y' = (x + 1)..10000000000
View == x
Inv == x < 3
====
