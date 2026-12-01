---- MODULE PrintErrorThenPrintT ----
\* ToString of [Nat -> F] fails on Nat; F, whose predicate prints, is not evaluated (TLC prints nothing).
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString([Nat -> {x \in SUBSET {1} : PrintT("LEAKED") /\ TRUE}])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
