---- MODULE CallDepthAfterError ----
\* The invariant fails deep in a recursion; the trace is then rebuilt by evaluating a recursion in Init.
EXTENDS Naturals
VARIABLE x
RECURSIVE Count(_)
Count(n) == IF n = 0 THEN 0 ELSE Count(n - 1)
RECURSIVE Boom(_)
Boom(n) == IF n = 0 THEN 1 \div 0 ELSE Boom(n - 1)
Init == x = Count(1500)
Next == x < 3 /\ x' = x + 1
Inv == x = 2 => Boom(5000) = 0
====
