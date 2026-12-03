---- MODULE SetBoundCrossEnumeratedThenHeld ----
\* A product of 1,001,000 tuples enumerated by \E, then held in a successor: TLC 1.7.4 fingerprints the state by
\* building the product (SetOfTuplesValue.fingerPrint: `this.convertAndCache()`) and fails at the 1,000,001st.
\* e176b1f, ba2df21 and c3a504a answered at one worker, taking the elements \E had cached as the built set.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == LET S == (1..1000) \X (1..1001) IN (\E t \in S : t = <<1000, 1001>>) /\ x' = S
====
