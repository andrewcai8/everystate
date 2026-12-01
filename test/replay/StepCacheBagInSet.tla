---- MODULE StepCacheBagInSet ----
\* BagIn of a bag read by the step cache in one state, and x a set in the next: the cached answer must not
\* stand for the set, which BagIn fails on (TLC fails it too).
EXTENDS Naturals, Bags
VARIABLES x, y
Init == (x = <<1>> \/ x = {1}) /\ y = 0
Next == IF BagIn(1, x) THEN y' = 1 /\ UNCHANGED x ELSE UNCHANGED <<x, y>>
====
