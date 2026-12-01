---- MODULE HugeComprehensionStep ----
\* A step builds a set of 1,000,001 elements, counting duplicates as TLC 1.7.4 counts them: its set comprehension
\* adds every element it computes to the set it builds and fails at the 1,000,001st (TLCGlobals.setBound), so
\* {i % 2 : i \in 1..1000001} fails though it has two elements. 1,000,000 is allowed (the first state's y).
\* This build fails at the same step (HugeComprehensionStep.new.out); 0.4.1 answered.
EXTENDS Naturals, FiniteSets
VARIABLES x, y
Init == x = 0 /\ y = Cardinality({i : i \in 1..1000000})
Next == \/ x = 0 /\ x' = 1 /\ y' = {i % 2 : i \in 1..1000001}
        \/ x = 1 /\ UNCHANGED <<x, y>>
====
