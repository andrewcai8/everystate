---- MODULE SetEqSameLazyCupPastBound ----
\* S = S for SUBSET (1..19) \cup SUBSET (1..19): TLC 1.7.4 builds the lazy \cup to compare it (SetCupValue.equals:
\* `this.convertAndCache()`), with its duplicates, and fails at the 1,000,001st. c3a504a answered TRUE.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == (SUBSET (1..19)) \cup (SUBSET (1..19)) IN S = S
====
