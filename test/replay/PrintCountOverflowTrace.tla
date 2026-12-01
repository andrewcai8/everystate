---- MODULE PrintCountOverflowTrace ----
\* TLC prints a product as written once the count of its factors so far passes an int, before it reaches an
\* empty factor: (1..100000 \X 1..100000 \X {}), where everystate printed {}.
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init == x = 0 /\ y = <<(1..100000) \X (1..100000) \X {}, [a : 1..100000, b : 1..100000, c : {}], (SUBSET (1..40)) \X {}>>
Next == x = 0 /\ x' = 1 /\ y' = y
Inv == x # 1
====
