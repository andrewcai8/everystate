---- MODULE SetBoundDiffOverLazyCup ----
\* A difference of a lazy \cup that holds SUBSET (1..19) twice, counted: TLC 1.7.4 builds it from SetDiffValue's
\* enumerator, which walks the \cup's sides in turn (SetCupValue.Enumerator), so each subset is added twice, 1,048,574
\* elements, and fails. Every earlier build answered (P_BC13).
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(((SUBSET (1..19)) \cup (SUBSET (1..19))) \ {{}}) > 0
====
