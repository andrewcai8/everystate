---- MODULE SafetyShapedEffects ----
\* A temporal property whose counterexample is a finite behaviour (no fairness condition), whose predicates
\* print, and a step that prints: the search stops when the state that completes the counterexample is
\* expanded, having evaluated a node's predicates on each state it was paired with as the state was expanded
\* (twice at x = 1 and 2: two nodes), as TLC's search pairs them; 0.4.1 searched every state and then
\* checked, each predicate once a state (.new.out). TLC 1.7.4 checks it as a liveness property (exit 13).
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Count == x < 6 /\ PrintT(<<"step", x>>) /\ x' = x + 1
Spec == Init /\ [][Count]_x
One == PrintT(<<"one", x>>) /\ x = 1
NotThree == PrintT(<<"q", x>>) /\ x # 3
NeverThree == [](One => []NotThree)
====
