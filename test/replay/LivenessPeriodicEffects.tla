---- MODULE LivenessPeriodicEffects ----
\* A liveness property whose predicate prints, under a fairness condition whose action prints, with the first
\* temporal check during the search at the first state (.env): each predicate and each step of the check is
\* evaluated once, as often as 0.4.1 evaluates it in its one check at the end, but at the check that first
\* needs it (.new.out), so what it prints comes between what the search prints.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == PrintT(<<"step", x>>) /\ x' = (x + 1) % 4
P == PrintT(<<"P", x>>) /\ x = 2
Spec == Init /\ [][Next]_x /\ WF_x(Next)
Prop == []<>P
====
