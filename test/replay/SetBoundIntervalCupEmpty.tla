---- MODULE SetBoundIntervalCupEmpty ----
\* (1..1000001) \cup {}: TLC 1.7.4 (IntervalValue.cup) adds the interval's elements first, whatever the right side,
\* and fails at the 1,000,001st; 0.4.1 answered.
EXTENDS Naturals
VARIABLE x
Init == x = ((1..1000001) \cup {})
Next == x' = x
====
