---- MODULE SetBoundCupConvertedState ----
\* A lazy \cup held in the initial state is converted when TLC 1.7.4 fingerprints the state (SetCupValue.fingerPrint:
\* `this.convertAndCache()`), so the successor's larger \cup of it holds its 300,000 distinct elements and 500,000
\* more, and answers. c3a504a failed, counting the duplicates again; so would a state read back (spilled, or handed
\* to another worker) that forgot it was converted.
EXTENDS Naturals
VARIABLES x, y
Init == x = ((1..300) \X (1..1000)) \cup ((1..300) \X (1..1000)) /\ y = 0
Next == (y = 0 /\ x' = x \cup ((1..500) \X (1..1000)) /\ y' = 1) \/ (y = 1 /\ UNCHANGED <<x, y>>)
====
