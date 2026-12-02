---- MODULE SetBoundCupEnumeratedThenHeld ----
\* SUBSET (1..19) \cup SUBSET (1..19) enumerated by \E, then held in a successor: \E does not convert the lazy \cup
\* (TLC 1.7.4's SetCupValue enumerator walks both sides), so fingerprinting the state builds it with its duplicates
\* and fails at the 1,000,001st of 1,048,576. e176b1f, ba2df21 and c3a504a answered at one worker.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == LET S == (SUBSET (1..19)) \cup (SUBSET (1..19)) IN (\E e \in S : e = {}) /\ x' = S
====
