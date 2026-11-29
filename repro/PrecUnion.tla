---- MODULE PrecUnion ----
VARIABLE x
Init == x = {1} \cup UNION {{2}, {3}} \cup {4}
Next == UNCHANGED x
====
