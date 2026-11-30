---- MODULE AssumeFileOverwritten ----
EXTENDS Naturals, Json
VARIABLE x
ASSUME JsonSerialize("rw.json", <<1>>) /\ JsonDeserialize("rw.json") = <<1>>
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == IF x = 3 THEN JsonSerialize("rw.json", <<2>>) /\ FALSE ELSE TRUE
====
