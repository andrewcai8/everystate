---- MODULE PrintErrorNestedTuple ----
\* ToString of a tuple whose first element TLC cannot enumerate (Nat \cup {1}) fails, and the set filter
\* after it, which calls ToString itself, is not evaluated: an inner print does not clear the outer one's error.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString(<<Nat \cup {1}, {x \in SUBSET {1} : ToString(x) # ""}>>)>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
