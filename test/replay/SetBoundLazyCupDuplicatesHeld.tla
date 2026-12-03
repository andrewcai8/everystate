---- MODULE SetBoundLazyCupDuplicatesHeld ----
\* SUBSET (1..19) \cup SUBSET (1..19) held in a state: TLC 1.7.4 keeps it lazy (SetCupValue) and builds it to
\* fingerprint the state by adding each side's elements, duplicates too, so it fails at the 1,000,001st of
\* 1,048,576; 0.4.1 answered.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = (SUBSET (1..19)) \cup (SUBSET (1..19))
Next == x' = x
Inv == TRUE
====
