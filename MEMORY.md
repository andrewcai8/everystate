# Memory per state

everystate used to hold every state it found, in full, until the search ended: 400 B to 3 KB a
state on large models. A model with 141 million states took 57 GB, and models that TLC finishes in
a 6 GB heap ran out of memory at 15.5 GB and at 62 GB. Now a state is held only until it has been
expanded. The states still to be expanded are held within a memory budget and spill to disk past
it, and every state found is written, serialized, to an archive file on disk, from which a
counterexample is printed (perf 1; before it, a counterexample some of whose states were dropped was
printed by a new search with one worker that keeps them all, as 0.4.1 did, which doubled the time
of a violating search). Verdicts, state counts, depth and traces are unchanged. The sections on review
rounds 1 to 3 describe a rebuild of dropped states that round 4 replaced.

## Where the bytes went

Measured with the `memstats` cargo feature: a counting allocator, and `EVERYSTATE_MEM_STATS=1`
prints the live heap bytes per level, split by structure. `-workers 4`. Before is the base commit
(875466d, everystate 0.4.1). After is this branch with `-frontier-mb 2048`.

| extsync-v4 `held` (4,368,726 states, liveness), bytes per state | before | after |
|---|---:|---:|
| fingerprint set | 46 | 23 |
| per-state vectors (window, parent, action; before also level and outdegree) | 46 | 31 |
| recorded graph (liveness) | 162 | 162 |
| serialized states in memory | 429 | 290 |
| states rebuilt as values for liveness | 2,390 | 0 |
| peak live heap | 12,807 MiB | 4,500 MiB |
| peak RSS | 12.5 GiB | 4.0 GiB |

| cross-owner `owner_sends`, bytes per state | before (3.97M states) | after (23.9M states) |
|---|---:|---:|
| fingerprint set | 25 | 17 |
| per-state vectors | 23 | 14 |
| serialized states in memory (the frontier, within the budget) | 1,164 | 89 |
| other (workers, caches, decoded states) | 5 | 63 |
| live heap | 4,616 MiB | 4,189 MiB |

Full states were the bulk: 96% of the live bytes on the safety row, and on the liveness row 62%
during the search and 90% once liveness had rebuilt them. After the change the frontier held in
memory stays within the budget and the workers' memory stays the same whatever the number of
states, so each further state costs its fingerprint-set slot and its vector entries, about 30
bytes.

## The design

- **Fingerprint lookups (perf 1).** In flat mode the search takes the fingerprint of every successor
  whose hashing evaluates nothing first (`value::word_ahead`: it hashes the successor unless a set in it
  is lazy and not yet enumerated, or an interval of more than 2^16 numbers), prefetches its slots in the
  fingerprint set, then looks them up, so the lookups overlap their cache (and TLB) misses. Any other
  successor is fingerprinted in its turn, as 0.4.1 does: hashing a lazy set enumerates it, which runs a
  filter's predicate (speed 1, fix 1). The workers do the same at the successors' level, and the merge
  prefetches the slot of the entry 16 ahead.
- **Visited states.** Each state keeps a fingerprint-set slot (fingerprint and id, linear probing,
  at most three quarters full), its parent's id and the action that reached it. Its level comes
  from the first id of each level, since ids grow with the level in a breadth-first search.
  Outdegrees are kept as a histogram.
- **States held.** `Checker::states` is a window over ids `base..`. A state leaves it once it has
  been expanded. A state is held as a value or serialized in the `Queue` (src/queue.rs). The
  parallel search's states are always serialized there. The sequential search serializes the
  states it finds once those held as values would pass the budget.
- **Spill.** The queue holds batches of consecutive states. A batch closed while the batches in
  memory are over the budget goes to a temporary file, unlinked as soon as it is created. The
  batch is read back when the search reaches it, and a file is dropped once none of its batches is
  held, so the disk holds about what the frontier does. The budget is `-frontier-mb N`, by default
  a quarter of the memory available to the process (MemAvailable, capped by the cgroup limit). A
  parallel level is searched a slice at a time, at least 1 MB of consecutive states or one batch,
  whichever is larger (perf 1; a slice was one batch, 4 KB with `-frontier-mb 0`, which gave each slice
  to one worker), so only that much of the frontier has to be in memory.
- **Archive (perf 1).** Once the states found pass the keep budget below, every state is also written,
  serialized, to an unlinked temporary file (`queue::Archive`) when the search forgets it after
  expanding it (`Checker::release`), in id order from 0: batches of about 1 MB of consecutive states,
  each its count, the end of each state and their bytes, with 16 bytes of index in memory per batch.
  A state the search found but never expanded is never archived, and none of a behaviour's states but
  the last is one (a violation leaves 24 to 43 % of the states found unexpanded on the large violating
  Minds rows). When a state is found, which variables it shares with its parent is noted beside it
  (`Checker::shared`: by identity, as `par::ser_row` tells them, pointer compares only); when it is
  archived, only the others are serialized, from the state itself (`Archive::push_shared`), and an
  initial state, or one held serialized (by the workers, or by the queue past its budget), is archived
  whole. A behaviour's archived states are read in order, each a successor of the one before, so a
  shared variable is the very value read back for the parent. The archive is given up, and its file
  deleted, past its budget (`EVERYSTATE_ARCHIVE_MB`, by default a quarter of the memory available,
  since on a tmpfs the file is memory), when a state cannot be serialized (a set filter or a lazy
  function in a variable), or when its file cannot be written. Once the search keeps every state
  (order-dependence) it takes no more states and keeps those it has.
- **Traces.** A behaviour is printed from the states the search found: those still held, as values
  or in the queue, and the dropped ones read back from the archive. That is the liveness and `-dump`
  precedent (they print from serialized states), and what 0.4.1 printed: with one worker the search
  is 0.4.1's search, with its caches filled in the same order, and a serialized state is the same
  value (a set filter, whose caches decide its elements, is never serialized). With workers it is
  what 0.4.1 printed with as many workers. Only when a state of the behaviour was dropped and the
  archive does not hold it (the archive was given up, or `EVERYSTATE_ARCHIVE_MB=0`) is the report
  printed by a new run of the same binary (`cli::exact_run`): the first run execs
  this program with the hidden flag `-exact-report FILE`, a process that holds only what FILE holds
  (the first run's report without the behaviour, its exit status and what it found) and runs the new
  search as its child (`-exact-child`), with one worker, every state held as a value from the start, no spill
  (`checker::KEEP_ALL`, an unlimited budget), which is how 0.4.1 holds them. Its caches (the
  definitions, the function memos, the step cache, the elements of lazy sets) start empty and fill
  as the search's own did, so what it prints is what 0.4.1 prints with one worker, by construction.
  The new run reads the same specification
  (it checks a hash of the configuration and the module sources, else gives up), prints nothing until
  its report, and its report (verdict, behaviour, counts, exit status; "Finished in" counts from the
  first run's start) is printed after the first run's own output (header, what the search printed,
  progress), only if it found what the first run found: the same kind of verdict, property, message
  and counts, reached at the same point of the first run's output (the initial states printed, the
  temporal checking started). The child's output is held until it ends, and printed only if its last
  line says it printed a report; anything else (a setup error once the specification was edited, a
  panic, a signal, its memory or time limit, another result) prints the first run's report with a
  line on standard error and the first run's exit status. The exec frees the first run's states.
- **When there is no new run.** Where a new run would be needed (a dropped state the archive does not
  hold): if the specification ran a command, wrote or appended to a file
  anywhere (its constants, the actions it is split into, its symmetry set, an ASSUME, a step, a
  temporal property; every evaluator's host is `host::Watched` from `model::build_model` on) or read
  the clock (`intern::unrepeatable`, which nothing clears), a new run would do it again or see
  another time; if the new run passes its memory cap (nine tenths of the memory available when it
  starts, or EVERYSTATE_TRACE_MB) or its time limit (60 s plus three times the first run's time times
  its workers, or EVERYSTATE_TRACE_TIMEOUT), both enforced by the process that waits for it, fails, or
  finds another result: the verdict and counts are printed without the behaviour and a line on
  standard error says why. That report is built from the result with no behaviour, so it evaluates
  nothing of the specification (an ALIAS was evaluated there once, and printed or ran its commands
  twice). Never a behaviour that is not the search's own or the new run's, and never a verdict but
  the search's.
- **`-no-trace` (perf 1).** For a run that only needs the verdict, such as a mutant's: the report is
  built from the result with no behaviour, as above, but with nothing on standard error, and no state
  is archived (`queue::NO_TRACE`, which `archive_budget` reads as a budget of 0), so no new run is
  ever needed. The output is the one without the flag less the behaviour's lines; a trace that is the
  verdict's own subject (an initial state that violates an invariant or a property, or whose
  evaluation failed: `cli::trace_is_subject`) is still printed within the verdict. Nothing evaluates
  an ALIAS, so its commands do not run (AliasEffectsWorkers, LivenessAliasEffects:
  `<Case>.notrace.out`). The search is the same search: the flag changes what is written, not what
  is explored. The new search of `exact_run` already stops where the first one stopped, at the
  violation, which is why it cost a whole first search; it now runs only when the archive is given
  up, and never with `-no-trace`.
- **Evaluation.** Every evaluation starts at call depth 0, and a failed one no longer leaves the
  depth raised (it did, so an evaluation after an invariant failed deep in a recursion hit the
  recursion limit). Whether a state is in the model (constraints at the successor's level, action
  constraints at the parent's) is one function for the search loop and the workers.
- **Sets read back from the queue** have lost what their elements' caches held, and membership no
  longer depends on those caches but for a filter, so a set answers the same in memory and read back.
  The rules are TLC 1.7.4's, read from its classes (Tool's \cap, \cup and \, SetEnumValue,
  IntervalValue, SetCupValue, SetCapValue, SetDiffValue, UnionValue, SetOfTuplesValue,
  SetOfRcdsValue, Sequences, ModelValue): `A \ B` with an explicit A (an enumeration or an interval),
  `A \cap B` with an explicit side (the left one first) and `A \cup B` with two explicit sides are
  reduced when built (`eval::set_cap`, `eval::set_union`); `A \cup B` with one explicit side is that
  side if it is empty, else a union that asks it first; otherwise a difference, intersection, union or
  UNION is kept, and a membership test asks its parts in order (left, then right; UNION's sets in
  order) however often its elements were computed. A filter answers from its elements once they are
  known, as TLC's once converted. In a set of tuples or sequences a string is the tuple of its
  characters; a set of records, tuples or sequences fails on a value TLC converts to none of them (a
  function whose domain holds only numbers is in no set of tuples); a typed model value fails in all
  of them, in an interval and in Nat, Int and STRING, and an untyped one is in none. The queue writes
  a union, intersection or UNION as it is and computes nothing on reading. Everything else a cache
  holds changes only speed.
- **With workers**, the verdict and counts are the search's, and the behaviour is the one the workers
  found, printed from their states, as 0.4.1 prints it with as many workers (perf 1; rounds 4 and 5
  printed one worker's report from a new search). It can differ from one worker's in the way 0.4.1's
  workers do: each thread has its own step cache, which finds an entry by the values a step reads, so
  `z' = y` gives one thread `1..3` and another `{1, 2, 3}`, and a step that reads ToString(z) is taken
  by one and not the other; and each thread caches a definition when it first evaluates it, so a
  filter reading TLCGet("level") holds other elements. Which worker gets there first decides, so such
  a specification can print another behaviour from one run to the next, as with 0.4.1 and TLC. Where
  the new run still prints a report (a dropped state the archive does not hold), the report of the
  violation is one worker's when the new run finds the same violation with the same counts at the same
  point, and otherwise the search's own report without the behaviour, with a line on standard error.
  With one worker both are 0.4.1's.
- **Order-dependent specifications.** Once the search evaluates something whose result depends on
  the order of exploration or on the outside world (TLCSet, TLCGet of a register or statistic,
  RandomElement, JavaTime, a file read, written or tested for, a command run), every state from then
  on is kept. ASSUME counts too, so a specification that is order-dependent from ASSUME or its first
  states keeps every state and its behaviours are printed from them, as 0.4.1 printed them and
  without running anything again.
- **Liveness and `-dump`** need the whole graph, so they keep every state, serialized and spilled
  past the budget. They no longer rebuild every state as a value at the end of the search. Liveness
  decodes every state once, in id order, each sharing with its parent (decoded before it) every
  variable encoded as the parent's, as the search's own states share the variables a step leaves
  untouched (perf 1, `Liveness::preload`): about what the states take as values with one worker, where
  each decoded alone took several times that. Past the queue's budget it gives that up and decodes
  states through a table sized by the budget, some of them again.
- **Simulation and `conform`** keep their own paths (a behaviour at a time).
- `-workers N` gives the same ids, counts, traces and graph as one worker, as before.

## Measurements

### Large models

Modal xlarge copies (inside: `nproc` 2, `free` 12.7 GiB, no cgroup files; 0.4.1 reached 38.5 GB
in one, so the real limit is higher), `-workers 8`, run by `es-compare.ts` (verdict, states, wall
seconds, peak RSS in MiB from `getrusage`). Before is the pinned 0.4.1 binary. After is this branch's
release build with `-frontier-mb 2048`. "Spill" is the peak growth of the temporary filesystem.

| row | states | verdict | before RSS, s | after RSS, s | spill | bytes/state |
|---|---:|---|---:|---:|---:|---:|
| connector-leader `holder_one_leader` | 141,151,458 | pass | 57 GB (earlier run) | 8,003, 231 s | 0.94 GB | 404 → 59 |
| owner-effects `mind_live` (liveness) | 3,923,191 | pass | killed at 15.5 and 62 GB | 6,989, 246 s | 4.39 GB | > 15,800 → 1,868 |
| wa-live `design` (liveness) | 10,172,852 | pass | killed at 15.5 and 62 GB | 7,957, 372 s | 2.86 GB | > 6,100 → 820 |
| cross-owner `owner_sends` | 27,293,164 | pass | 38,502, 383 s | 3,562, 360 s | 2.18 GB | 1,479 → 137 |
| extsync-v4 `held` (liveness) | 4,368,726 | pass | 12,820, 85 s | 4,164, 96 s | 0 | 3,077 → 999 |
| extsync-v4 `held`, default budget | 4,368,726 | pass | | 8,605, 88 s | 0 | 2,065 |

Where both ran, the state counts and verdicts are the same. The "before" times and the "after"
times of a row come from the same copy, run one after the other. A liveness model under a small
budget decodes states again during the liveness check: extsync-v4 `held` takes 96 s at 2 GB and
88 s at the default budget, against 85 s before. On a 501,490-state liveness row of v4-postgres,
`-workers 4` on a shared 32-core host: 35.7 s and 1,739 MiB before; after, 23.4 s and 1,776 MiB at
the default budget, 36.3 s and 502 MiB at `-frontier-mb 256`, 49.8 s and 242 MiB at 64.

### Benchmark

`scripts/bench.mjs` models, release builds of the base and of this branch, one worker, median of 3,
both orders on the same Modal copy:

| model | base s | new s | new s (new first) | base s (new first) | RSS base / new MiB |
|---|---:|---:|---:|---:|---:|
| ACP_SB_TLC | 0.17 | 0.18 | 0.17 | 0.17 | 29 / 16 |
| StaleShrinkV6Wait2x | 0.16 | 0.16 | 0.16 | 0.16 | 29 / 17 |
| Barriers | 1.19 | 1.19 | 1.19 | 1.20 | 23 / 15 |
| SimpleRegular | 2.08 | 2.03 | 2.04 | 2.22 | 163 / 43 |
| Paxos | 0.39 | 0.40 | 0.40 | 0.39 | 52 / 50 |
| VoteProof | 3.46 | 3.41 | 3.46 | 3.45 | 18 / 15 |
| MCNanoMedium | 8.90 | 8.99 | 9.02 | 8.94 | 617 / 184 |
| MCBakery | 5.05 | 4.98 | 4.88 | 4.87 | 214 / 195 |
| MCLamportMutex | 6.53 | 6.18 | 6.11 | 6.41 | 533 / 83 |
| MCbtree | 7.30 | 7.18 | 7.22 | 7.26 | 195 / 45 |
| GameOfLife | 5.81 | 5.77 | 5.84 | 5.82 | 37 / 36 |

The largest slowdown is 1% (MCNanoMedium). Counts agree on every model.

### Same results

The whole output of a run (verdict, counts, depth, outdegree, every trace state and action), apart
from times, is byte-identical between the base and this branch:

- tlaplus/Examples, the 149 exhaustive-search models up to 30 s: 149 of 149, at one worker, at
  `-workers 4` with the parallel search forced on and `-frontier-mb 0` (every batch but the oldest
  spills), and at one worker with `-frontier-mb 0`. The manifest check (`npm run
  conformance:examples`, 5 s) gives 121 of 122 for both, the one failure being EWD998ChanTrace,
  whose trace file the checkout lacks.
- TLC's test-model directory, 423 configurations: identical on every one the base finishes within
  60 s (418 or 419 per configuration, the same three configurations).
- The pstack statechart corpus: 33 of 33.
- 157 rows of the Minds formal suite (134 violating rows, two per promise, and 23 larger passing
  rows), in the same configurations.
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27.

## Exact traces (review round 1)

A review found traces that the rebuild got wrong or could not take: under a VIEW, Init reading
TLCGet("level") printed states no behaviour has (the rebuild ran Init at level 1, the search at
0), and without a VIEW the same mismatch panicked; a file read before the specification wrote
it, and JavaTime in Init, did the same; a failed recursion left the call depth raised, so the
rebuild of a recursive Init hit the recursion limit; a liveness search with no state panicked.
The design changes are in "The same context", "The same state" and "If a rebuild fails anyway"
above. `test/replay.mjs` (in `npm test`) runs those cases and the review's suite with one worker,
`-frontier-mb 0`, 4 workers and the rerun, against what 0.4.1 printed; its eight repros fail on
c667a51 and pass now.

Measured again after the fix (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, two runs
each, alternating; c667a51 is the branch before the fix):

| row | states | c667a51 RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| extsync-v4 `held` (liveness) | 4,368,726 | 4,163 / 4,188, 101 / 78 | 4,165 / 4,168, 82 / 82 | 1,000 |
| cross-owner `owner_sends` | 27,293,164 | 3,567 / 3,561, 275 / 279 | 3,547 / 3,566, 269 / 267 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 349 / 353 | 349 / 352 | 244 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 495 / 480 | 498 / 500 | 200 |

The full fingerprints cost 8 bytes a state under a VIEW or SYMMETRY (up to twice that while
their vector grows) and nothing otherwise. Benchmark models, one worker, median of 3, both orders,
twice (Modal copy): every model within 1.5% of 0.4.1 and of c667a51; MCNanoMedium, the one with a
VIEW, is 1.4% slower than c667a51 (hashing every new state's variables once more) and the same as
0.4.1.

Whole outputs again byte-identical to 0.4.1, apart from times:

- tlaplus/Examples (149 models up to 30 s): 149 of 149 at one worker, at `-frontier-mb 0`, at
  `-workers 4 -frontier-mb 0` with the parallel search forced on (against 0.4.1 at `-workers 4`),
  and with `EVERYSTATE_REBUILD=rerun`.
- TLC's test-model directory (423 configurations, 60 s): 418 or 419 identical per configuration;
  the rest are a model 0.4.1 runs out of memory on that now runs to the time limit
  (InfiniteStateSpace), a model both run out of memory on at different allocation sizes
  (Github710b), three both time out on, and EWD840 at `-workers 4 -frontier-mb 0`, which takes
  3 min 24 s here and on c667a51 (53 s at the default budget, 55 s at `-frontier-mb 16`).
- 164 Minds formal rows (134 violating, two per promise, and 30 larger passing ones) at one
  worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and (violating rows) the rerun: 626 of 626.
  The four largest violating rows of send-once, the promise with a VIEW (1.3 to 3.2 million
  states), at one worker, `-frontier-mb 0`, `-workers 4` and the rerun: 16 of 16, the two
  largest compared without their once-a-minute progress lines.
- `scripts/fuzz-specs.mjs`, 300 random specifications: 298 identical (2 time out on both) at one
  worker, `-frontier-mb 0` and the rerun. The pstack statechart corpus: 33 of 33.
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay 17 of 17.

## Exact verdicts (review round 2)

A second review found two defects the first round's fixes brought in:

- **The full fingerprint enumerated lazy sets.** It was taken with `value_word`, which enumerates
  a lazy set and caches its elements. On a variable the VIEW leaves out, 0.4.1 never enumerated
  the set at discovery, so a set filter's predicate ran at level 1 instead of when the
  specification first asked for its elements, at another level and with other registers. Verdicts
  went wrong both ways: `y = {s \in SUBSET {1} : TLCGet("level") = 1}` with `Inv == x = 2 => y =
  {{}, {1}}` was reported as passing where TLC and 0.4.1 report Inv violated, and a filter that
  sets a register failed an invariant that 0.4.1 passes. A filter's PrintT printed before the
  search instead of with the trace, and SUBSET (1..22) took 1.2 GB where 0.4.1 takes 8 MB. Now the
  full fingerprint evaluates nothing ("The same state" above).
- **The exact fallback re-ran ASSUME and ran in the search's final context.** `rerun` evaluated
  ASSUME again: a TLCSet there counted twice (an ALIAS printed the register as 2), an ASSUME that
  read its register back, or a file the search had since overwritten, failed and the trace was
  lost, and an IOExec ran its command twice. It also ran with the registers and the stop request as
  the search left them: an invariant that set TLCSet("exit", TRUE) stopped it before it found the
  states. Now the order-dependence flag is cleared before ASSUME, the rebuild runs in the context
  saved after ASSUME, the rerun starts after ASSUME, and the muted host runs no command ("The same
  context", "If a rebuild fails anyway" and "Order-dependent specifications" above).

Looked at for the same kind of defect, the rebuild and the full fingerprint evaluate only what the
search evaluated on the same states, at the same level and in the same context: Init, the
successors of a rebuilt state, the constraints, and the VIEW or symmetry fingerprint. The queue,
the workers, `-dump` and liveness serialize and decode states structurally (a set filter is never
serialized, so a state holding one is held as a value) and size them without enumerating. A state
decoded from the queue has lost the elements its lazy sets had cached, so a big SUBSET held in
serialized states is enumerated again where 0.4.1 enumerated it once: the same values, more time.
Under EVERYSTATE_CACHE_STATS the step statistics count the rebuild's evaluations too.

`test/replay.mjs` runs 13 more cases (30 in all), with 3 workers instead of 4, compares what a case
writes to `side.log`, and runs a case with a `<Case>.limit` file in that much address space on
Linux (ViewSubsetHuge: 3 GB, in which dab87ae, the branch before this round, runs out of memory).
All 13 fail on dab87ae; the earlier 17 still pass.

Measured again (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, dab87ae and now alternating,
two runs each); no row with a VIEW falls back to keeping every state:

| row | states | dab87ae RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| cross-owner `owner_sends` | 27,293,164 | 3,543 / 3,547, 371 / 361 | 3,544 / 3,545, 360 / 361 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 349 / 352, 10.4 / 10.3 | 353 / 353, 10.4 / 10.4 | 246 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 491 / 499, 21.3 / 21.3 | 491 / 497, 21.4 / 21.4 | 198 |

Benchmark, one worker, median of 3, both orders: MCNanoMedium (VIEW) 13.11 / 13.14 s against
dab87ae and 188 MiB in all runs (615 MiB for 0.4.1); MCbtree, MCBakery and MCLamportMutex within
1% of dab87ae and of 0.4.1.

Whole outputs again byte-identical to 0.4.1, apart from times: tlaplus/Examples 149 of 149 at one
worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and the rerun; TLC's test-model directory
419, 418, 418 and 419 of 423 in those four ways, the rest the same models as in round 1; 134 violating
Minds rows at one worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and the rerun, 536 of
536, and 30 passing rows at the first three, 90 of 90; send-once's four largest violating rows in
four ways, 16 of 16. `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay
30 of 30. At most eight tlaplus/Examples modules (a grep of their ASSUME lines) have an ASSUME
that evaluates something order-dependent; those now keep every state, as 0.4.1 did. No Minds
model has one.

## Exact traces (review round 3)

A third review found the second round's full fingerprint deciding by what had been cached:

- **Wrong and lost traces.** `known_word` gave a word or gave up depending on the elements a lazy
  set had cached and the hashes cached in values, filled by whatever had evaluated the set (an
  action property, an invariant, another worker) in that thread, and lost when a state was
  serialized. The search and the rebuild then disagreed on one state. With `y = SUBSET {0, 1}` shared
  through a LET by three successors of a state, the first of which an action property enumerated,
  and `y = {{}, {0}, {1}, {0, 1}}` written out in the third, the search recorded the second; the
  rebuild, in which nothing had enumerated the set, rejected it and accepted the third, whose value
  word is the same, and the trace went on with `ToString(y) = "SUBSET {0, 1}"` from a state where it
  is false: not a behaviour of the specification. The same with workers, spilled states and the
  rerun lost the trace instead. Now the full fingerprint is how the state is represented
  (`rep_word`, "The same state" above), the same wherever and whenever it is taken.
- **A failed replay reached the rerun.** The context the search started in was put back before the
  replay only, so a replay that set TLCSet("exit", TRUE) on a branch only the wrong state takes
  stopped the rerun, and the trace was lost. Both ways start from it now.
- **An interval was walked through.** `y = 1..50000000` under a VIEW took 0.35 s a state, hashed
  number by number; its representation is its two bounds (3 ms for the whole run, as 0.4.1).

Does the representation decide what follows from a state? Printing does: ToString, PrintT and the
trace print an interval as `lo..hi`, SUBSET b as `SUBSET b`, a function or record set as such, and a
union, intersection, difference or filter as its elements, which for all but a filter follow from
its parts. Elsewhere a value's caches change only speed and, in one place, an error message: a
membership test in a union, intersection or difference uses its cached elements if it has them and
its parts otherwise, which word a type error differently. Two caches give a value another
representation:

- A LET whose value is a set filter keeps the filter's elements, computed in the context of its
  first evaluation, and gives those afterwards. The first evaluation's state holds a filter and is
  kept with every later one.
- 0.4.1's step cache finds an entry by the values of what a step reads, so a state can get the
  successors of an equal state represented otherwise: with `y` = `1..3` in one initial state and
  `{1, 2, 3}` in another, `z' = y` gives `z = 1..3` in both, which TLC would print as `{1, 2, 3}` in
  the second. This is 0.4.1's behaviour and is kept; past its warm-up whether a step uses the cache
  is decided by timing, so such a specification's output is not fixed even in 0.4.1. Under a VIEW a
  rebuild that meets the other representation no longer accepts it and takes the trace from the
  rerun, whose cache starts empty as the search's did. Without a VIEW or SYMMETRY the fingerprint is
  of values and the rebuild takes the first successor that has it, the one the search took, unless
  the step cache has since replaced the entry that gave it (a follow-up, not seen in any corpus).

Value hashing now caches a composite's hash in the composite only when every set in it is
explicit, where value and representation have one word, so `rep_word` can read it. The words of a
composite with an interval or a lazy set inside, if it has eight parts or more, go to two small
tables of each thread, one per word, by address with a weak reference so that the address is not
reused while the entry lives (4096 entries each); a smaller one is hashed again. Fingerprints are
unchanged.

`test/replay.mjs` runs 14 more cases (44 in all) and two more modes, 3 workers and the rerun each
with every state spilled, which three of the lost traces needed; a `.timeout` file stops a case (the
interval of ten billion numbers, 20 s). On 0a94896 13 cases fail every time and one most times
(which worker finds the state decides); all pass now.

`test/replay-fuzz.mjs` (`npm run fuzz:replay`) generates specifications aimed at this class and
compares the whole output with 0.4.1's at one worker in the six modes: a VIEW (or SYMMETRY) that
leaves out the variable holding the sets; successors of one state with the same view holding a lazy
set (SUBSET, \X, [D -> R], a record set, an interval, a filter, a union or difference of them)
shared through a LET or a top-level definition, and the same set written out as its elements, worked
out by the generator so that nothing evaluates the lazy one; later steps that read the
representation (ToString, PrintT, TLCSet("exit", TRUE) on the branch only a wrong state takes);
action properties, invariants and guards that enumerate the set; TLCGet and TLCSet; an ALIAS; up to
1100 initial states, past the 1024 at which the sequential search starts spilling. Half follow the
shape a wrong or lost trace needs, half are drawn freely.

On Modal copies: 50,000 specifications (seeds 31 and 32, 25,000 each), 49,987 identical in all six
modes; the other 13 differ only with 3 workers, and there 0.4.1 with 3 workers prints the same (each
has a definition `{e \in [D -> R] : TLCGet("level") > 1}`: a thread caches a definition when it
first evaluates it, so a worker enumerates the filter at another level than the main thread does;
the fuzzer counts these apart). On 0a94896, the first 5,000 of each seed: 121 of 10,000 differ, in
every class above (wrong states at one worker, lost traces with spilling, workers and the rerun).

The whole outputs, apart from times, are again those of 0.4.1, on Modal copies: tlaplus/Examples
149 of 149 at one worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` (against 0.4.1 at
`-workers 4`) and the rerun; TLC's test-model directory 419, 418, 418 and 419 of 423 those four ways,
the rest the models of rounds 1 and 2 (EWD840 at `-workers 4 -frontier-mb 0` takes 201 and 203 s
here, 207 and 210 s on 0a94896, past the 60 s limit, and prints what 0a94896 prints); 134 violating Minds rows
at one worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0`, the rerun, and the rerun with
`-frontier-mb 0`, 670 of 670, and 30 passing rows the first three ways, 90 of 90; send-once's four
largest violating rows four ways, 16 of 16. `npm test`: 42 of 42, community fixtures 21 of 21,
workers 27 of 27, replay 44 of 44.

Measured again (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, 0a94896 and now alternating,
two runs each); the numbers are those of round 2:

| row | states | 0a94896 RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| cross-owner `owner_sends` | 27,293,164 | 3,544 / 3,543, 362.6 / 362.7 | 3,551 / 3,548, 361.5 / 364.5 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 355 / 343, 10.5 / 10.5 | 347 / 352, 10.4 / 10.3 | 244 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 494 / 493, 21.4 / 21.7 | 491 / 494, 21.2 / 21.1 | 198 |

Benchmark, one worker, median of 3, both orders, in the same copy: MCNanoMedium (VIEW) 13.14 and
13.00 s against 13.11 and 13.03 s for 0a94896 and 13.04 and 13.12 s for 0.4.1, 188 MiB (615 MiB for
0.4.1); MCbtree, MCBakery and MCLamportMutex within 1.5% of both. A composite holding an interval,
hashed once per state: a function of 300 such records takes 91 ms (92 ms on 0a94896), 104 ms with a
VIEW (104 ms); with `-frontier-mb 0`, where no state read back has a cached hash, 1.84 to 1.89 s
(1.80 to 1.81 s), and EWD840 at `-workers 4 -frontier-mb 0` 201 and 203 s (207 and 210 s).

A budget of a few megabytes makes small batches: `-frontier-mb 0` (every batch but the oldest
spills, for testing) searches a parallel level 4 KB at a time. Spill files go to `TMPDIR`; on a
tmpfs they take memory as well.

## Exact traces (review round 4)

A fourth review found wrong and lost traces again, each from a cache the earlier rounds had not
looked at: a definition holding a set filter whose predicate reads TLCGet("level") (`Def::cache`,
`LazyFcn::memo`), filled after the first states were dropped, so the replay and the in-process rerun
saw another `{} \in D` than the search did; 0.4.1's step cache, which finds a successor by the values
a step reads, so `z' = y` gives `1..3` where y is `{1, 2, 3}`, a step the replay, whose cache was cold,
could not take again; and set caches the queue drops, so that `~(1 \in y)` answered otherwise once a
state had been spilled. Evaluation is not a pure function of the state, so no rebuild could give
those caches the search's history. The design changed instead ("Traces" and "When there is no new
run" above): the search decides the verdict and counts as before, and a behaviour some of whose
states it dropped, or that workers found, is printed by a new run of the same binary with one worker
that holds every state from the start, as 0.4.1 does. A new process starts with cold caches and
fills them as the search did, so its report is what 0.4.1 prints with one worker. The replay, the
in-process rerun, the representation words (`rep_word`, `known_word` and their tables), the full
fingerprints, the saved evaluator contexts, the muted host and `EVERYSTATE_REBUILD` are gone:
664 lines of src/ went and 491 came (value.rs is 0.4.1's again but for set membership; the new run
is most of cli.rs's 235), and against 0.4.1 the branch now adds 945 lines net where aca0f15 added
1,118.

Two refinements came from measuring it: the first search execs the new one, so nothing of it stays
in memory beside it, and while the states found take less than a sixteenth of the queue's budget
(at most 256 MB) none is dropped, so a small violating model prints its behaviour from its own
states with no new search.

Set membership, the third finding, is not a trace bug: in memory 0.4.1 answered where TLC 1.7.4
fails. TLC's verdicts, taken first (`P3a`: `(SUBSET {0, 1}) \cap {}` held in a state, `1 \in y`
passes under TLC and 0.4.1; `P3d`: `(SUBSET {0, 1}) \ (SUBSET {0, 1})`, fails under TLC, passes
under 0.4.1) and probes of every lazy kind, in a state and not, were read as TLC testing both sides
only for a difference and a union, an intersection, a UNION and a filter in a state answering from
their elements once converted. That was wrong for all but the filter (review round 5): TLC's union,
intersection and UNION always test their parts, and P3a passes because TLC reduces
`(SUBSET {0, 1}) \cap {}` to `{}` when it builds it. So a difference tests both sides whatever it
holds, and (round 4 only) a union, intersection or UNION was written to the queue with its elements
computed and read back with them computed again, which answered FALSE where TLC fails. Testing a difference's sides then answered FALSE where TLC fails for a set, a number or a
record in `S \X T`, anything but a record in `[f : S]` and a set, a number or a record in Seq(S),
which everystate had always done; these now fail as TLC's do (probed against TLC; functions and
strings there still answer FALSE, where TLC fails on some).

Tests. `test/replay.mjs` runs its cases in four modes (one worker, `-frontier-mb 0`, 3 workers, 3
workers with `-frontier-mb 0`), with 13 new cases, 57 in all: eleven round-4 repros, one for a
command run after states were dropped (no behaviour printed, a line on standard error, in the modes
that drop states) and one for membership in a set of tuples (TLC's verdict). Eight of the new
cases fail on aca0f15: five of its bugs, and the three where this branch prints otherwise by design. Every repro of rounds 2, 3 and 4 (130 specifications
under `tmp/r2-verify`, `r3-verify` and `r4-verify`) gives 0.4.1's one-worker output in the four
modes, but P3d, which gives TLC's error. `test/replay-fuzz.mjs` has three more families: a set
filter definition, or a function of one, reading TLCGet("level"), tested for membership at one level
and enumerated at another; z' = y across a lazy set and its elements, read with ToString, with up to
1100 initial states so that the step cache warms; intersections, differences and unions of lazy sets
in a state, tested for membership with values of other types, past the 1024 states at which the
search spills. A violating specification must give 0.4.1's one-worker output in every mode; with
`--tlc`, one printed the same in every mode but not as 0.4.1 prints it counts as TLC's when its kind
of verdict and its counts are TLC's.

On Modal copies, seeds 41 and 42, 12,500 specifications each, the final build: 0 differences in
25,000. Counted apart, as the fuzzer's header says: 525 the same in every mode where TLC's verdict
differs from 0.4.1's (423 with TLC's kind of verdict and counts, 102 failing as TLC does at another
step); and with workers only, 197 passing ones as 0.4.1 with 3 workers prints them, 161 whose verdict
with workers is 0.4.1's with workers but not its one worker's (the step cache: TLC's verdict is the
workers' in 117, one worker's in 37, and an error in 7), 322 violating ones whose report is one worker's but whose search printed what
0.4.1's workers print, and 27 with a definition holding a level-reading filter. On aca0f15 the first 5,000 of seed
41: 197 differences, 50 of them traces lost ("could not be rebuilt"); with one worker 50 from a
level-reading filter definition and 35 from the step cache, 41 only once spilled from a lazy
intersection or difference, the rest only with workers.

The whole outputs, apart from times, on Modal copies of the final build:

- The Minds formal rows: the 134 violating rows at one worker, `-frontier-mb 0`, `-workers 4` and
  `-workers 4 -frontier-mb 0`, all against 0.4.1 at one worker, 536 of 536; 30 passing rows the
  first, second and fourth way, 90 of 90; send-once's four largest violating rows four ways, 16 of 16.
- tlaplus/Examples (149 models up to 30 s): 149 of 149 at one worker, at `-frontier-mb 0`, at
  `-workers 4 -frontier-mb 0` against 0.4.1 at one worker (`engine-diff.mjs --no-worker-note`, which
  drops the line saying the search goes on with one worker) and against 0.4.1 with 4 workers.
- TLC's test-model directory (423 configurations, 60 s): 418 identical in each of the four ways, the
  rest the models of earlier rounds (Github710b and InfiniteStateSpace run out of memory or time,
  EWD840 at `-workers 4 -frontier-mb 0` past 60 s, three both time out).
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay 57 of 57.

Cost, on a Modal xlarge copy (rows-cost.ts, median of three runs, peak RSS from wait4, which a
process keeps across exec). The 134 violating rows against 0.4.1 at one worker:

| run | total s (0.4.1: 50.3) | rows over 2x and 50 ms longer | worst row | peak RSS above 0.4.1's |
|---|---:|---:|---|---:|
| one worker | 82.9 (1.65x) | 1 | connector-leader `mutant_take_per_run` 5.94 -> 12.02 s (2.02x) | 0 of 134 |
| `-frontier-mb 0` | 102.4 (2.04x) | 25 | the same row 2.38x | 0 of 134 |
| `-workers 4` | 65.3 (1.30x) | 0 | | 23 (0.4.1 with 4 workers: 28) |
| `-workers 4 -frontier-mb 0` | 109.9 (2.19x) | 26 | the same row 2.45x | 9 |

At one worker the 127 rows under a second take 1.02x to 1.15x (their states are all kept, and none
needs a new search); the seven over a second, whose states pass the keep budget, take 1.70x in
all. `-frontier-mb 0` drops every state, so every violation takes the new search, at its start-up
cost on the small rows. With workers the report comes from one worker: against 0.4.1 with 4 workers
the time is 3.51x. Before the exec and the keep budget (25b3b7c, a spawned new search and every state
dropped) one worker took 1.81x, 16 rows over 2x, and the waiting first search added 13 to 19 MB.

Passing rows, `-workers 8 -frontier-mb 2048`, aca0f15 and this branch alternating, two runs each:

| row | states | aca0f15 RSS MiB, s | now RSS MiB, s |
|---|---:|---:|---:|
| cross-owner `owner_sends` | 27,293,164 | 3,549 / 3,546, 271 / 294 | 3,549 / 3,553, 283 / 274 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 355 / 356, 7.4 / 7.9 | 343 / 341, 8.0 / 7.8 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 494 / 498, 15.0 / 15.1 | 480 / 482, 16.0 / 16.1 |

The two VIEW rows again, run directly three times each in one copy, aca0f15 and this branch in
turn, with EVERYSTATE_PAR_DEBUG: `gpt_mail_legacy` 15.26 / 15.12 / 15.22 s against 14.75 / 14.64 /
15.01 s, `person_gmail` 7.47 / 7.44 / 7.70 s against 7.18 / 7.17 / 7.38 s, the same levels and states
searched by the workers and none handed back, and about 3% less CPU in the workers; the 6% above
was the copies, not the build.

WASM: the WebAssembly build cannot start a process, so it keeps every state (`KEEP_ALL`), as 0.4.1
did, and prints every behaviour from them.

## The seams of the new run (review round 5)

A fifth review found five defects, each where the new run of round 4 meets the rest:

- **A lost verdict.** If the specification, a module or the configuration was edited into a broken
  file while it was checked, the new run's setup failed behind its closed output, printed nothing and
  exited 150 or 151, and the saved report was gone. Now the process the first run execs holds that
  report and runs the new search as its child; the child's output is held until it ends and printed
  only if its last line, a word only that process knows, says it printed a report. Whatever else
  stops the child (a setup error, a panic, a signal, its memory or time limit, which the waiting
  process enforces, so the checker no longer polls them) prints the saved report with a line on
  standard error and the first run's exit status. The failure printing nothing is gone by
  construction, not by a check for each cause.
- **An ALIAS evaluated twice.** Building the saved report under `-workers N` printed the behaviour
  the workers found, so an ALIAS that printed or ran a command did it there and again in the new run.
  The saved report now has no behaviour, so it evaluates nothing of the specification.
- **Effects outside the search.** `Watched`, which notes a command run or a file written, covered
  only `Checker::run`, so one in a constant (`CONSTANT C <- Op`), the set an action is split over, the
  symmetry set or a temporal property (prepared before the search, checked after it) went unnoticed
  and the new run did it again. Every evaluator's host is `Watched` from `model::build_model` on, and
  nothing swaps it back or clears the mark; a worker's refused effect is not noted.
- **Membership where TLC errors.** Round 4 read TLC's behaviour from probes, wrongly. Its classes say:
  a union, intersection or UNION always tests its parts; `A \cap B` and `A \cup B` with an explicit
  side are reduced when built (Tool's \cap and \cup, SetEnumValue.cap/cup, IntervalValue.cap/cup); a
  string is a tuple of characters; a typed model value fails in sets of tuples, records, functions and
  sequences, intervals, Nat, Int and STRING ("Sets read back from the queue" above). Round 4 computed
  a union's elements again on reading a state and answered FALSE where TLC fails; it no longer does,
  and computes nothing on reading (review follow-up 6).
- **Stdout stitched across the exec.** With workers the first run printed its phase lines, and the new
  run's report could contradict them: a second "Computing initial states...", other counts than the
  progress line's, or a pass after the search had found a violation. The new run now prints its report
  only for what the search found, the same kind of verdict, property, message and counts at the same
  point of the output, and never a verdict but the search's ("With workers" above, the README and
  `--help`).

Lines of src/: 497 added, 245 removed (cli.rs: the supervisor and what the child must find; value.rs:
TLC's membership; checker.rs: the limits polled in the search loop, gone).

Tests. `test/replay.mjs` runs 13 more cases (70 in all), each of which fails on 95bf3d3: four
specifications edited into broken files or deleted mid-run (`<Case>.mutate`), in text and JSON; two
ALIASes that print and run a command; six commands or writes in a constant, an action split, a
symmetry set and three temporal properties; and the level-reading definition of S9a. The harness
compares a case with `<Case>.<mode>.out` in one mode, keeps side.csv, and takes flags per case.
`test/membership.mjs` (in `npm test`) checks 2832 cells against TLC 1.7.4's verdicts in
`test/membership.tsv`: 24 values, 44 sets, inline, held in a state and held in one of 1101 initial
states, at one worker and with every state spilled; 95bf3d3 gives another verdict in 304, this branch
in none but 10 (filters held in a state, where TLC searches the sorted elements and fails comparing a
record with a tuple, or orders a typed model value before a set; 0.4.1 differs the same way). The
grid's TLC verdicts were taken on an E2B copy, every held cell the same held in a state and in one
of 1101 initial states.

`test/replay-fuzz.mjs` has two more families. Effects: an ALIAS that prints and runs a command, and
a command or a file write in a constant, an action split, a symmetry set, an ASSUME, a temporal
property or its bound, or a step, with side.log and side.csv compared after every run. Workers that
disagree: a level-reading filter definition the initial predicate uses, and z' = y across an interval
and its elements under a temporal property. Standard error is kept after standard output, and every
output must be coherent (`incoherent`: no initial states announced or finished twice, no initial state
violated after they finished, no pass beside an error, the counts after the temporal checking those
of the progress line before it). The workers categories follow the rule above. On 95bf3d3, 3,000
specifications of seed 71 (E2B copy): 268 differences, each an ALIAS evaluated twice (104), an effect
repeated (60) or an incoherent output (125: initial states announced twice 77, an initial state
violated after they finished 77, counts after the temporal checking 48, the temporal checking never
finished 30).

The final build, seeds 72 and 73, 10,000 specifications each, on E2B copies: 0 differences in 20,000.
Counted apart: 257 where a command ran and the behaviour is not printed (0.4.1's verdict, counts and
files, each effect once); 503 passes with workers as 0.4.1 with 3 workers prints them; 181 violations
with workers whose report is one worker's after the search's own lines; 1,257 with workers where one
worker finds another result and the search's verdict is printed without the behaviour, as 0.4.1 with 3
workers finds it; 35 level-reading definitions and 5 step-cache specifications with workers, printed by
the rule; 866 with TLC's verdict and counts where 0.4.1 differs, 288 with an error where TLC fails at
another step, 2 with an error where TLC fails comparing other values first; and 2 with 0.4.1's error
at the same step but for the order of a union with one explicit side (a VIEW hides it from TLC's
fingerprint, and everystate, as 0.4.1, sorts the union's elements and fails where TLC enumerates it).
A first run of those seeds left 11 such differences uncounted, which gave the last three categories.

The whole outputs, apart from times and progress lines, on E2B copies of the final build, against
0.4.1 at one worker: the 134 violating Minds rows at one worker, `-frontier-mb 0`, `-workers 4` and
`-workers 4 -frontier-mb 0`, 536 of 536; the 23 passing rows the same four ways (against 0.4.1 with 4
workers in the worker modes), 92 of 92; TLC's test-model directory of the tlaplus checkout at hand (282
specification and configuration pairs), 280 identical in each of the four ways, the other two timing
out at 60 s on both sides. `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27,
replay 70 of 70, membership 2832 of 2832. Nothing here touches the search loop but for the removal of
the limits it polled, so the round-4 measurements stand.

## Perf 1: the second search, and what else cost time

Release 1 (minds-0.4.1.1) took 38 s on TLC's test model Calculator where 0.4.1 takes 18 s, and 1.65x
0.4.1's time on the violating Minds rows at one worker (round 4's table). Calculator is not a passing
model: x overflows TLC's 32-bit integers at depth 32, after 31,276,327 states, so it ends in an error
with a 32-state behaviour most of whose states release 1 had dropped.

### Where the time went

Every commit built the same way (`cargo build --release`, Rust 1.100.1, glibc, mimalloc) and timed in
one E2B copy per benchmark (8 vCPU, 15 GB), builds alternating, three runs each (`harness/bench.ts`:
wall seconds, peak RSS from wait4 and the sampled process tree). The pinned 0.4.1 and release 1 musl
binaries (v041-musl, rel1-musl) ran beside the local builds and match them. Medians of three runs in
seconds, with the ratio to 875466d in the same mode; 082be6a, 0307572, bd3c069 and bc3b135, the
frontier's own commits before dab87ae, were timed on Calculator and MCNanoMedium only:

One worker:

| commit | Calculator | MCNanoMedium | first_upload_link_unordered | keyless_ring_one | roll_relink_stamped | owner_day | mutant_fact_without_stamp | mutant_take_per_run | mutant_person_snapchat_no_stranded_pass |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| v041-musl | 23.0 (1.08x) | 16.9 (1.00x) | 59.1 (1.01x) | 55.2 (1.02x) |  |  |  |  | 121.2 (1.00x) |
| 875466d | 21.3 (1.00x) | 16.9 (1.00x) | 58.6 (1.00x) | 54.1 (1.00x) | 115.5 (1.00x) | 130.8 (1.00x) | 178.9 (1.00x) | 10.8 (1.00x) | 120.8 (1.00x) |
| dbc21e4 | 21.0 (0.99x) | 16.7 (0.99x) | 58.2 (0.99x) | 54.8 (1.01x) | 112.4 (0.97x) | 131.4 (1.00x) | 179.1 (1.00x) | 10.8 (1.00x) | 120.3 (1.00x) |
| 5aff66f | 20.7 (0.97x) | 16.9 (1.00x) | 58.3 (0.99x) | 55.3 (1.02x) | 112.3 (0.97x) | 132.4 (1.01x) | 179.6 (1.00x) | 10.4 (0.96x) | 120.2 (1.00x) |
| 082be6a | 21.2 (1.00x) | 16.9 (1.00x) |  |  |  |  |  |  |  |
| 0307572 | 22.4 (1.05x) | 16.9 (1.00x) |  |  |  |  |  |  |  |
| bd3c069 | 22.6 (1.06x) | 16.6 (0.99x) |  |  |  |  |  |  |  |
| bc3b135 | 21.1 (0.99x) | 16.9 (1.00x) |  |  |  |  |  |  |  |
| dab87ae | 20.2 (0.95x) | 17.0 (1.01x) | 58.4 (1.00x) | 56.0 (1.04x) | 112.5 (0.97x) | 132.0 (1.01x) | 177.8 (0.99x) | 10.7 (0.99x) | 121.8 (1.01x) |
| 0a94896 | 20.0 (0.94x) | 17.1 (1.01x) | 59.7 (1.02x) | 55.4 (1.02x) | 112.2 (0.97x) | 130.4 (1.00x) | 176.3 (0.99x) | 11.1 (1.02x) | 122.9 (1.02x) |
| aca0f15 | 20.5 (0.96x) | 16.8 (0.99x) | 59.6 (1.02x) | 55.3 (1.02x) | 112.2 (0.97x) | 131.1 (1.00x) | 176.2 (0.98x) | 10.7 (0.99x) | 123.5 (1.02x) |
| 95bf3d3 | 40.3 (1.90x) | 16.7 (0.99x) | 59.3 (1.01x) | 55.2 (1.02x) | 113.1 (0.98x) | 262.4 (2.01x) | 174.7 (0.98x) | 22.3 (2.06x) | 246.2 (2.04x) |
| 9d3f6f8 | 38.8 (1.83x) | 16.5 (0.98x) | 59.9 (1.02x) | 55.8 (1.03x) | 112.1 (0.97x) | 262.6 (2.01x) | 178.5 (1.00x) | 21.7 (2.01x) | 244.1 (2.02x) |
| 10b13d6 | 38.8 (1.83x) | 16.7 (0.99x) | 60.1 (1.03x) | 55.7 (1.03x) | 112.5 (0.97x) | 263.7 (2.02x) | 175.8 (0.98x) | 22.8 (2.11x) | 243.2 (2.01x) |
| rel1-musl | 39.5 (1.86x) | 16.7 (0.99x) | 60.8 (1.04x) | 55.7 (1.03x) |  |  |  |  | 243.6 (2.02x) |

With `-workers 4`:

| commit | Calculator | MCNanoMedium | first_upload_link_unordered | keyless_ring_one | roll_relink_stamped | owner_day | mutant_fact_without_stamp | mutant_take_per_run | mutant_person_snapchat_no_stranded_pass |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| v041-musl | 14.0 (1.23x) | 5.0 (1.02x) | 36.5 (1.03x) | 35.7 (1.05x) |  |  |  |  | 44.7 (1.03x) |
| 875466d | 11.4 (1.00x) | 4.9 (1.00x) | 35.5 (1.00x) | 34.2 (1.00x) | 41.8 (1.00x) | 34.6 (1.00x) | 50.4 (1.00x) | 5.1 (1.00x) | 43.4 (1.00x) |
| dbc21e4 | 11.3 (0.99x) | 4.9 (1.00x) | 35.3 (1.00x) | 35.4 (1.04x) | 42.0 (1.01x) | 34.5 (1.00x) | 50.6 (1.01x) | 5.1 (1.01x) | 43.2 (1.00x) |
| 5aff66f | 12.2 (1.07x) | 4.9 (1.00x) | 35.6 (1.00x) | 35.3 (1.03x) | 42.1 (1.01x) | 34.3 (0.99x) | 49.8 (0.99x) | 5.0 (0.99x) | 42.7 (0.98x) |
| 082be6a | 11.1 (0.97x) | 4.9 (1.00x) |  |  |  |  |  |  |  |
| 0307572 | 11.4 (1.00x) | 5.0 (1.01x) |  |  |  |  |  |  |  |
| bd3c069 | 11.2 (0.98x) | 4.9 (1.00x) |  |  |  |  |  |  |  |
| bc3b135 | 10.9 (0.96x) | 5.0 (1.02x) |  |  |  |  |  |  |  |
| dab87ae | 11.1 (0.97x) | 5.0 (1.02x) | 37.7 (1.06x) | 43.1 (1.26x) | 43.2 (1.04x) | 33.5 (0.97x) | 46.7 (0.93x) | 4.1 (0.82x) | 36.9 (0.85x) |
| 0a94896 | 11.3 (0.99x) | 4.9 (1.01x) | 38.3 (1.08x) | 43.3 (1.27x) | 43.0 (1.03x) | 33.5 (0.97x) | 46.8 (0.93x) | 4.0 (0.79x) | 37.9 (0.87x) |
| aca0f15 | 11.6 (1.01x) | 5.0 (1.01x) | 37.9 (1.07x) | 43.0 (1.26x) | 43.2 (1.03x) | 33.4 (0.97x) | 47.3 (0.94x) | 4.1 (0.82x) | 38.2 (0.88x) |
| 95bf3d3 | 31.0 (2.71x) | 4.8 (0.98x) | 38.3 (1.08x) | 43.2 (1.26x) | 43.6 (1.04x) | 164.2 (4.74x) | 221.3 (4.40x) | 15.2 (2.99x) | 160.3 (3.69x) |
| 9d3f6f8 | 31.1 (2.72x) | 4.8 (0.98x) | 38.9 (1.10x) | 46.9 (1.37x) | 43.8 (1.05x) | 164.6 (4.75x) | 224.4 (4.46x) | 15.4 (3.03x) | 159.7 (3.68x) |
| 10b13d6 | 31.6 (2.77x) | 4.9 (1.00x) | 38.8 (1.09x) | 42.9 (1.25x) | 43.8 (1.05x) | 164.2 (4.74x) | 223.8 (4.45x) | 14.9 (2.95x) | 158.8 (3.66x) |
| rel1-musl | 34.3 (3.00x) | 5.0 (1.02x) | 39.8 (1.12x) | 43.6 (1.27x) |  |  |  |  | 161.1 (3.71x) |

With `-frontier-mb 0`, which commits before 0307572 do not have (ratio to 875466d at one worker):

| commit | Calculator | MCNanoMedium | first_upload_link_unordered | keyless_ring_one | roll_relink_stamped | owner_day | mutant_fact_without_stamp | mutant_take_per_run | mutant_person_snapchat_no_stranded_pass |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0307572 | 35.7 (1.68x) | 19.7 (1.17x) |  |  |  |  |  |  |  |
| bd3c069 | 37.2 (1.75x) | 19.6 (1.16x) |  |  |  |  |  |  |  |
| bc3b135 | 35.2 (1.66x) | 19.9 (1.18x) |  |  |  |  |  |  |  |
| dab87ae | 35.9 (1.69x) | 19.6 (1.16x) | 73.2 (1.25x) | 105.2 (1.95x) | 122.6 (1.06x) | 135.5 (1.04x) | 184.6 (1.03x) | 15.6 (1.45x) | 137.6 (1.14x) |
| 0a94896 | 39.9 (1.88x) | 19.5 (1.16x) | 72.5 (1.24x) | 103.1 (1.91x) | 124.6 (1.08x) | 135.9 (1.04x) | 185.1 (1.03x) | 15.4 (1.42x) | 140.2 (1.16x) |
| aca0f15 | 36.9 (1.74x) | 19.5 (1.16x) | 72.5 (1.24x) | 106.0 (1.96x) | 121.4 (1.05x) | 136.9 (1.05x) | 186.5 (1.04x) | 15.2 (1.41x) | 140.9 (1.17x) |
| 95bf3d3 | 57.1 (2.68x) | 19.7 (1.17x) | 72.5 (1.24x) | 104.1 (1.92x) | 124.7 (1.08x) | 269.0 (2.06x) | 187.6 (1.05x) | 26.7 (2.47x) | 260.4 (2.16x) |
| 9d3f6f8 | 57.1 (2.69x) | 19.5 (1.16x) | 72.8 (1.24x) | 105.1 (1.94x) | 124.1 (1.07x) | 265.3 (2.03x) | 187.9 (1.05x) | 27.5 (2.54x) | 262.8 (2.18x) |
| 10b13d6 | 56.8 (2.67x) | 19.4 (1.15x) | 72.4 (1.23x) | 106.1 (1.96x) | 127.2 (1.10x) | 268.7 (2.05x) | 184.0 (1.03x) | 26.6 (2.46x) | 259.8 (2.15x) |
| rel1-musl | 62.0 (2.92x) | 19.9 (1.18x) | 73.7 (1.26x) | 102.8 (1.90x) |  |  |  |  | 263.9 (2.19x) |

With `-workers 4 -frontier-mb 0` (ratio to 875466d with 4 workers):

| commit | Calculator | MCNanoMedium | first_upload_link_unordered | keyless_ring_one | roll_relink_stamped | owner_day | mutant_fact_without_stamp | mutant_take_per_run | mutant_person_snapchat_no_stranded_pass |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0307572 | 12.7 (1.11x) | 21.0 (4.29x) |  |  |  |  |  |  |  |
| bd3c069 | 13.0 (1.14x) | 21.0 (4.29x) |  |  |  |  |  |  |  |
| bc3b135 | 14.9 (1.31x) | 21.2 (4.33x) |  |  |  |  |  |  |  |
| dab87ae | 13.1 (1.15x) | 21.1 (4.32x) | 78.9 (2.22x) | 109.0 (3.19x) | 126.5 (3.03x) | 140.8 (4.06x) | 192.8 (3.83x) | 16.5 (3.24x) | 146.9 (3.39x) |
| 0a94896 | 14.2 (1.24x) | 21.3 (4.34x) | 77.8 (2.19x) | 112.4 (3.29x) | 127.3 (3.05x) | 136.9 (3.95x) | 192.3 (3.82x) | 17.0 (3.35x) | 148.1 (3.41x) |
| aca0f15 | 14.3 (1.25x) | 21.2 (4.33x) | 80.0 (2.25x) | 112.9 (3.30x) | 127.3 (3.05x) | 137.4 (3.97x) | 190.9 (3.79x) | 16.4 (3.23x) | 148.3 (3.42x) |
| 95bf3d3 | 32.5 (2.84x) | 21.0 (4.28x) | 79.1 (2.23x) | 110.8 (3.24x) | 128.7 (3.08x) | 270.3 (7.80x) | 368.6 (7.32x) | 27.9 (5.50x) | 270.3 (6.23x) |
| 9d3f6f8 | 32.7 (2.87x) | 21.1 (4.30x) | 79.8 (2.25x) | 109.5 (3.20x) | 126.6 (3.03x) | 267.4 (7.72x) | 372.7 (7.40x) | 27.8 (5.48x) | 272.4 (6.28x) |
| 10b13d6 | 31.8 (2.79x) | 21.2 (4.33x) | 79.3 (2.23x) | 110.1 (3.22x) | 129.1 (3.09x) | 268.0 (7.74x) | 371.9 (7.39x) | 28.1 (5.55x) | 272.3 (6.28x) |
| rel1-musl | 34.5 (3.02x) | 21.3 (4.34x) | 80.3 (2.26x) | 112.4 (3.29x) |  |  |  |  | 270.1 (6.22x) |

Rounds 0 to 3 cost nothing at one worker. Round 4 (95bf3d3), the new search that prints a behaviour of
dropped states (`cli::exact_run`), doubles every row whose behaviour needs a dropped state: it searches
again, with one worker, up to the violation. With workers the total is 2.7x to 4.8x, since that new
search has one worker; release 1 ran it after every violation the workers found. Calculator's first
search alone (the new search switched off, `EVERYSTATE_TRACE_TIMEOUT=0`) takes what 0.4.1 takes, within
the huge-page noise below: 18.2 against 18.0 s in one copy, 21.1 against 17.4 s in another (five and
seven runs). Separately, round 1 (dab87ae) made keyless_ring_one, a passing row with a temporal
property, 1.26x slower with workers: the parallel search itself takes the same 17.5 to 18.1 s on 0.4.1,
release 1 and this branch (EVERYSTATE_PAR_DEBUG); the rest is liveness reading the workers' states
(below).

### Profiles

`perf record -F 997` on the profiling builds, in E2B copies (perf from linux-tools-generic, libc6-dbg
for libc's symbols, call graphs with `--call-graph dwarf`):

- Calculator, release 1: the second search's work doubles every function of the search; nothing else
  is new. With the archive (be5652a), 16 to 18 % of the time showed in `__memmove_evex_unaligned_erms`
  under `Archive::push`; serializing in place moved the same samples to `row_fingerprint`. The time
  followed transparent huge pages (madvise mode on the copies): the same build took 18 or 22 s as the
  kernel did or did not back the 768 MB fingerprint table with huge pages (AnonHugePages read at 14 s:
  700 to 790 MB fast, 550 to 600 MB slow). The limiter was memory latency on the fingerprint set's 92
  million lookups, not the archive.
- The Minds rows (owner-sync wide_frame_partial, roll_relink_catchup, send-once gpt_mail_legacy): the
  same profile as 0.4.1 function for function, plus `ser_value` and `ser_var` (1 to 8 %) once the
  archive serialized every state; with the archive off the large violating rows take 0.93x to 1.00x of
  0.4.1's time.
- keyless_ring_one with workers: liveness decoded each state many times. Decoded alone a state is
  several times larger than the search held it (the variables a step leaves untouched are shared with
  the parent in the search, copied in each decoded state), so the table sized by the budget held a third
  of them.

### Changes, each with its gain

Medians of five runs (Calculator, MCNanoMedium) or three to five (Minds rows), the commit against the
one before it in the same copy:

| commit | change | gain |
|---|---|---|
| be5652a | the archive: a behaviour is printed from the states the search found, read back from disk, never from a second search; with workers, the workers' behaviour, as 0.4.1 prints it with as many workers | Calculator 46.3 -> 26.6 s at one worker, 36.2 -> 15.0 s with 4, 57.6 -> 38.9 s at `-frontier-mb 0` |
| 8e9ee61 | a spilled batch read back whole when read in order | Calculator at `-frontier-mb 0` 38.9 -> 27.4 s |
| 7c97596 | the workers get at least 1 MB of a level at a time | MCNanoMedium at `-workers 4 -frontier-mb 0` 22.6 -> 6.4 s; Calculator 19.6 -> 16.0 s |
| 7b95f6a | the fingerprint-set slots of a state's successors prefetched before the lookups (it evaluated later successors' filters first: fixed in speed 1, fix 1) | Calculator 26.3 -> 19.6 s at one worker, 28.8 -> 19.6 s at `-frontier-mb 0` |
| 97a4be6 | the same in the workers (and at the parent's level: fixed in speed 1, fix 1) | Calculator with 4 workers 15.2 -> 14.5 s |
| 582810d | the merge prefetches the slot of the entry 16 ahead | Calculator with 4 workers 12.8 -> 10.7 s (7 runs) |
| bbaf0c2 | the archive keeps a successor as the variables it does not share with its parent | connector-leader mutant_take_per_run 12.1 -> 11.2 s, invite-nudge late_retry_no_once 12.6 -> 12.1 s |
| c519757 | a state archived when it is expanded, not when it is found | no measurable time; 24 to 43 % fewer states written on the large violating rows |
| 487d7b2 | a variable and a function's domain serialized in place (the same bytes) | no measurable time at one worker; connector-leader with 4 workers 4.5 -> 4.3 s |
| 078977a | liveness decodes every state once, sharing what a step left untouched with the parent | keyless_ring_one with 4 workers 46.4 -> 30.6 s (0.4.1: 34.9 s); extsync-v4 first_upload_link_unordered 38.5 -> 34.0 s (0.4.1: 34.8 s) |
| 0cd18f6 | `-no-trace`: the verdict and counts without the behaviour, so no state is archived and no new search runs | the 134 violating rows 96.1 -> 93.9 s at one worker (0.4.1: 94.0 s), 35.5 -> 34.2 s with 4 (0.4.1: 38.2 s); wide_frame_partial 215.4 -> 205.5 s at one worker (0.4.1: 205.5 s) |

Tried and dropped, no measurable gain: reusing the archive's batch buffers, and serializing a state into
the archive's batch directly instead of through a buffer (both kept the 16 % of memmove samples, which
moved elsewhere); the time was the fingerprint set's memory stalls, which the prefetch addressed.

### Results

The final build (078977a; 0cd18f6 adds only `-no-trace`) against 0.4.1 (875466d) and release 1
(10b13d6): one E2B copy (8 vCPU, 15 GB) per two benchmarks, the builds in turn, five runs each
(three for snapchat_no_stranded_pass and wide_frame_partial, whose five-run copy ran out of time),
medians of the wall time and of the peak RSS. The Minds rows are the five slowest passing and the
five slowest violating rows. 0.4.1 has no `-frontier-mb`: in the `-frontier-mb 0` modes its column
is its time without the flag, holding every state in memory.

| bench | mode | 0.4.1 | release 1 | fix | fix / 0.4.1 | fix / release 1 |
|---|---|---:|---:|---:|---:|---:|
| Calculator | w1 | 17.8 s, 3,476 MB | 40.9 s, 3,187 MB | 18.9 s, 2,216 MB | 1.07x | 0.46x |
| Calculator | w1f0 | (17.8 s, no -frontier-mb) | 61.9 s, 3,187 MB | 22.1 s, 1,701 MB | 1.24x | 0.36x |
| Calculator | w4 | 11.6 s, 2,848 MB | 29.8 s, 3,187 MB | 10.7 s, 2,478 MB | 0.92x | 0.36x |
| Calculator | w4f0 | (11.6 s, no -frontier-mb) | 37.3 s, 3,187 MB | 10.8 s, 1,757 MB | 0.93x | 0.29x |
| MCNanoMedium | w1 | 16.8 s, 616 MB | 16.7 s, 557 MB | 16.8 s, 565 MB | 1.00x | 1.00x |
| MCNanoMedium | w1f0 | (16.8 s, no -frontier-mb) | 19.8 s, 47 MB | 20.0 s, 47 MB | 1.19x | 1.01x |
| MCNanoMedium | w4 | 5.0 s, 410 MB | 4.8 s, 294 MB | 5.1 s, 321 MB | 1.01x | 1.04x |
| MCNanoMedium | w4f0 | (5.0 s, no -frontier-mb) | 21.5 s, 56 MB | 6.0 s, 65 MB | 1.20x | 0.28x |
| gpt_mail_legacy | w1 | 180.7 s, 2,101 MB | 181.9 s, 464 MB | 186.9 s, 467 MB | 1.03x | 1.03x |
| gpt_mail_legacy | w1f0 | (180.7 s, no -frontier-mb) | 204.2 s, 120 MB | 204.9 s, 123 MB | 1.13x | 1.00x |
| gpt_mail_legacy | w4 | 55.2 s, 1,624 MB | 54.1 s, 408 MB | 57.6 s, 426 MB | 1.04x | 1.06x |
| gpt_mail_legacy | w4f0 | (55.2 s, no -frontier-mb) | 223.1 s, 151 MB | 73.2 s, 166 MB | 1.33x | 0.33x |
| roll_relink_catchup | w1 | 123.7 s, 953 MB | 125.7 s, 951 MB | 124.0 s, 947 MB | 1.00x | 0.99x |
| roll_relink_catchup | w1f0 | (123.7 s, no -frontier-mb) | 134.3 s, 219 MB | 133.2 s, 223 MB | 1.08x | 0.99x |
| roll_relink_catchup | w4 | 45.6 s, 2,649 MB | 46.9 s, 2,755 MB | 44.9 s, 1,295 MB | 0.98x | 0.96x |
| roll_relink_catchup | w4f0 | (45.6 s, no -frontier-mb) | 136.6 s, 250 MB | 60.9 s, 253 MB | 1.34x | 0.45x |
| first_upload_link_unordered | w1 | 58.4 s, 1,642 MB | 59.4 s, 1,608 MB | 58.4 s, 1,625 MB | 1.00x | 0.98x |
| first_upload_link_unordered | w1f0 | (58.4 s, no -frontier-mb) | 73.1 s, 519 MB | 71.8 s, 530 MB | 1.23x | 0.98x |
| first_upload_link_unordered | w4 | 35.0 s, 3,404 MB | 38.2 s, 2,158 MB | 33.1 s, 2,133 MB | 0.95x | 0.87x |
| first_upload_link_unordered | w4f0 | (35.0 s, no -frontier-mb) | 75.6 s, 544 MB | 39.8 s, 574 MB | 1.14x | 0.53x |
| keyless_ring_one | w1 | 54.0 s, 807 MB | 55.0 s, 806 MB | 54.5 s, 809 MB | 1.01x | 0.99x |
| keyless_ring_one | w1f0 | (54.0 s, no -frontier-mb) | 103.4 s, 437 MB | 104.6 s, 443 MB | 1.94x | 1.01x |
| keyless_ring_one | w4 | 35.3 s, 7,394 MB | 45.2 s, 5,062 MB | 29.7 s, 2,385 MB | 0.84x | 0.66x |
| keyless_ring_one | w4f0 | (35.3 s, no -frontier-mb) | 111.9 s, 469 MB | 73.2 s, 470 MB | 2.07x | 0.65x |
| roll_relink_stamped | w1 | 113.2 s, 857 MB | 115.4 s, 859 MB | 113.3 s, 859 MB | 1.00x | 0.98x |
| roll_relink_stamped | w1f0 | (113.2 s, no -frontier-mb) | 125.0 s, 185 MB | 125.3 s, 187 MB | 1.11x | 1.00x |
| roll_relink_stamped | w4 | 42.2 s, 2,440 MB | 43.7 s, 2,530 MB | 40.9 s, 1,184 MB | 0.97x | 0.94x |
| roll_relink_stamped | w4f0 | (42.2 s, no -frontier-mb) | 129.3 s, 218 MB | 56.5 s, 219 MB | 1.34x | 0.44x |
| owner_day | w1 | 132.1 s, 1,401 MB | 265.5 s, 1,359 MB | 133.7 s, 433 MB | 1.01x | 0.50x |
| owner_day | w1f0 | (132.1 s, no -frontier-mb) | 271.5 s, 1,359 MB | 136.9 s, 68 MB | 1.04x | 0.50x |
| owner_day | w4 | 34.5 s, 756 MB | 166.3 s, 1,359 MB | 34.2 s, 325 MB | 0.99x | 0.21x |
| owner_day | w4f0 | (34.5 s, no -frontier-mb) | 269.8 s, 1,359 MB | 36.6 s, 120 MB | 1.06x | 0.14x |
| mutant_fact_without_stamp | w1 | 180.9 s, 1,001 MB | 181.3 s, 988 MB | 181.5 s, 990 MB | 1.00x | 1.00x |
| mutant_fact_without_stamp | w1f0 | (180.9 s, no -frontier-mb) | 184.0 s, 250 MB | 183.1 s, 256 MB | 1.01x | 1.00x |
| mutant_fact_without_stamp | w4 | 51.0 s, 6,181 MB | 222.6 s, 1,000 MB | 47.6 s, 1,472 MB | 0.93x | 0.21x |
| mutant_fact_without_stamp | w4f0 | (51.0 s, no -frontier-mb) | 369.9 s, 1,001 MB | 57.6 s, 304 MB | 1.13x | 0.16x |
| mutant_take_per_run | w1 | 10.6 s, 901 MB | 21.6 s, 866 MB | 10.9 s, 471 MB | 1.03x | 0.51x |
| mutant_take_per_run | w1f0 | (10.6 s, no -frontier-mb) | 26.3 s, 865 MB | 14.7 s, 76 MB | 1.38x | 0.56x |
| mutant_take_per_run | w4 | 5.0 s, 1,565 MB | 15.0 s, 866 MB | 4.4 s, 444 MB | 0.87x | 0.29x |
| mutant_take_per_run | w4f0 | (5.0 s, no -frontier-mb) | 27.6 s, 866 MB | 5.5 s, 109 MB | 1.09x | 0.20x |
| mutant_person_snapchat_no_stranded_pass | w1 | 121.7 s, 2,577 MB | 246.9 s, 2,549 MB | 127.1 s, 1,891 MB | 1.04x | 0.51x |
| mutant_person_snapchat_no_stranded_pass | w1f0 | (121.7 s, no -frontier-mb) | 269.2 s, 2,549 MB | 139.8 s, 269 MB | 1.15x | 0.52x |
| mutant_person_snapchat_no_stranded_pass | w4 | 43.6 s, 8,988 MB | 160.8 s, 2,549 MB | 38.1 s, 1,288 MB | 0.87x | 0.24x |
| mutant_person_snapchat_no_stranded_pass | w4f0 | (43.6 s, no -frontier-mb) | 273.2 s, 2,549 MB | 48.8 s, 310 MB | 1.12x | 0.18x |
| wide_frame_partial | w1 | 205.5 s, 2,700 MB | 412.9 s, 2,691 MB | 215.4 s, 984 MB | 1.05x | 0.52x |
| wide_frame_partial | w1f0 | (205.5 s, no -frontier-mb) | 427.8 s, 2,691 MB | 222.0 s, 75 MB | 1.08x | 0.52x |
| wide_frame_partial | w4 | 58.3 s, 3,352 MB | 261.6 s, 2,691 MB | 58.0 s, 458 MB | 1.00x | 0.22x |
| wide_frame_partial | w4f0 | (58.3 s, no -frontier-mb) | 435.6 s, 2,691 MB | 84.4 s, 121 MB | 1.45x | 0.19x |

`-no-trace` on the large violating rows, in the same copies (three runs):

| bench | mode | 0.4.1 | release 1 | fix | fix -no-trace | fix / 0.4.1 | -no-trace / 0.4.1 | fix / release 1 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| owner_day | w1 | 132.0 s, 1,401 MB | 267.4 s, 1,359 MB | 133.9 s, 433 MB | 131.8 s, 431 MB | 1.01x | 1.00x | 0.50x |
| owner_day | w4 | 34.5 s, 756 MB | 167.1 s, 1,359 MB | 34.4 s, 321 MB | 34.0 s, 324 MB | 1.00x | 0.98x | 0.21x |
| mutant_take_per_run | w1 | 10.5 s, 901 MB | 21.5 s, 866 MB | 10.8 s, 471 MB | 10.4 s, 469 MB | 1.02x | 0.99x | 0.50x |
| mutant_take_per_run | w4 | 5.0 s, 1,566 MB | 15.4 s, 859 MB | 4.2 s, 455 MB | 3.9 s, 439 MB | 0.83x | 0.77x | 0.27x |
| mutant_person_snapchat_no_stranded_pass | w1 | 121.7 s, 2,577 MB | 246.9 s, 2,549 MB | 127.1 s, 1,891 MB | 128.2 s, 1,887 MB | 1.04x | 1.05x | 0.51x |
| mutant_person_snapchat_no_stranded_pass | w4 | 43.6 s, 8,988 MB | 160.8 s, 2,549 MB | 38.1 s, 1,288 MB | 37.3 s, 1,293 MB | 0.87x | 0.85x | 0.24x |
| mutant_fact_without_stamp | w1 | 186.6 s, 1,001 MB | 184.3 s, 988 MB | 180.1 s, 989 MB | 181.9 s, 990 MB | 0.97x | 0.98x | 0.98x |
| mutant_fact_without_stamp | w4 | 52.9 s, 6,181 MB | 232.9 s, 1,001 MB | 49.2 s, 1,472 MB | 51.2 s, 1,475 MB | 0.93x | 0.97x | 0.21x |
| wide_frame_partial | w1 | 205.5 s, 2,700 MB | 412.9 s, 2,691 MB | 215.4 s, 984 MB | 205.5 s, 979 MB | 1.05x | 1.00x | 0.52x |
| wide_frame_partial | w4 | 58.3 s, 3,352 MB | 261.6 s, 2,691 MB | 58.0 s, 458 MB | 55.7 s, 456 MB | 1.00x | 0.96x | 0.22x |

cross-owner owner_sends (passing, 27,293,164 states; Modal xlarge, runs as stated):

| mode | 0.4.1 | release 1 | fix |
|---|---:|---:|---:|
| `-workers 4` (two runs) | 708.1 s, 36,939 MB | 694.0 s, 4,729 MB | 685.3 s, 4,248 MB (0.97x) |
| one worker (one run) | 2,081 s, 30,679 MB | | 2,175 s, 7,782 MB (1.05x) |
| `-workers 4 -frontier-mb 0` (one run) | | 2,912 s, 1,604 MB | 979 s, 1,678 MB |

The Minds rows in all, the totals of each row's median of three runs (the 134 violating rows with
and without `-no-trace` in one copy, the 30 larger passing rows in three):

| rows | mode | 0.4.1 s | release 1 s | fix s | fix / 0.4.1 | fix / release 1 | rows over 1.2x | fix RSS / release 1 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| violating (134) | w1 | 94.0 | 157.2 | 96.1 | 1.02x | 0.61x | 0 | 0.82 |
| violating (134) | w1f0 | 94.0 | 193.8 | 109.5 | 1.17x | 0.57x | 5 | 0.70 |
| violating (134) | w4 | 38.2 | 127.9 | 35.5 | 0.93x | 0.28x | 0 | 0.76 |
| violating (134) | w4f0 | 38.2 | 216.5 | 41.0 | 1.07x | 0.19x | 3 | 0.68 |
| violating, -no-trace (134) | w1 | 94.0 | 157.2 | 93.9 | 1.00x | 0.60x | 0 | 0.82 |
| violating, -no-trace (134) | w1f0 | 94.0 | 193.8 | 107.2 | 1.14x | 0.55x | 5 | 0.70 |
| violating, -no-trace (134) | w4 | 38.2 | 127.9 | 34.2 | 0.90x | 0.27x | 0 | 0.76 |
| violating, -no-trace (134) | w4f0 | 38.2 | 216.5 | 39.3 | 1.03x | 0.18x | 1 | 0.68 |
| passing (30) | w1 | 302.9 | 309.3 | 304.4 | 1.00x | 0.98x | 0 | 1.00 |
| passing (30) | w1f0 | 302.9 | 386.7 | 369.7 | 1.22x | 0.96x | 9 | 1.01 |
| passing (30) | w4 | 148.3 | 147.9 | 141.3 | 0.95x | 0.96x | 0 | 0.59 |
| passing (30) | w4f0 | 148.3 | 402.5 | 191.0 | 1.29x | 0.47x | 13 | 1.03 |

In the modes 0.4.1 has, the fix is within 3% of 0.4.1's time in total at one worker (the 30 passing rows
1.005x, the five slowest 1.013x, the 134 violating rows 1.02x, the five slowest 1.03x) and under it with
4 workers (0.93x to 0.97x), with no row over 1.2x; with `-no-trace` the violating rows take 0.4.1's time
(1.00x at one worker) or less (0.90x and 0.94x with 4). What is left is the archive's writes, on a row
whose states pass the keep budget: wide_frame_partial takes 215.4 s with the archive and 205.5 s with
`-no-trace` (0.4.1: 205.5 s), gpt_mail_legacy 185.8 s with it and 179.9 s without it
(`EVERYSTATE_ARCHIVE_MB=0`; 0.4.1: 178.9 s, four runs), invite-nudge late_retry_no_once 1.12x.
snapchat_no_stranded_pass is 1.04x at one worker with and without `-no-trace`, within the runs' spread
and not explained. owner_sends takes 1.05x at one worker (one run) with a quarter of 0.4.1's memory.

At `-frontier-mb 0`, every state is written to disk and read back, which 0.4.1 never does: the fix
takes release 1's time or less on every row there, but some rows take over 1.2x of 0.4.1's time in
memory. The largest are passing rows with a temporal property (owner-effects store_edit_replica,
mind-mail asks_nothing_read: 2.5x to 3.1x), where liveness decodes states from disk again and
again: the preload is bounded by the frontier budget, 0 here, so liveness falls back to release 1's
table of 4,096 decoded states. The rest spend their time writing every state to disk and reading it
back.

Peak RSS: the totals are under release 1's or within 3% of them in every mode (passing 0.59 to 1.03 of
release 1's, violating 0.68 to 0.82), and far under 0.4.1's with workers. Three passing rows peak higher
than release 1 with workers, all under 0.4.1 (`-workers 4`, per commit in one copy): image-retention
rolled_keeps_running_image_with_breaker 181 to 317 MB from 078977a (the liveness preload; 0.4.1: 497
MB), mind-mail-held as_built 253 to 313 MB and inventory-reuse solo_no_share 235 to 257 MB from 7c97596
(a worker's slice of at least 1 MB; 0.4.1: 406 and 269 MB).

### Same results

The final build (078977a; f821530 changes only the fuzzer, 0cd18f6 adds only `-no-trace`), on E2B
copies:

- `npm test` on 0cd18f6: 47 of 47 node tests (the tlc-parity grid with except-key-type's EXCEPT
  cells among them), community fixtures 21 of 21 (FiniteSetsExtTests blocked, as listed), workers 27
  of 27, replay 70 of 70 in each of its ten modes (the no-archive and `-no-trace` modes included),
  membership 2832 of 2832; 078977a passed the same, replay in its six modes then.
- `-no-trace` on the Minds rows, against 0.4.1's output less the behaviour: the 134 violating rows
  at one worker, `-frontier-mb 0`, `-workers 4` and `-workers 4 -frontier-mb 0`, 536 of 536;
  send-once's four largest violating rows the same four ways, 16 of 16.
- `test/replay-fuzz.mjs`, seeds 101 and 102, 10,000 specifications each, six modes against 0.4.1:
  0 different in 20,000; 14,832 identical in all six modes. Counted apart by the rules above: 265
  where, with no archive, the search ran a command or wrote a file and a behaviour of dropped states
  is not printed (0.4.1's verdict, counts and files, each effect once); with workers, 530 passing and
  1,088 violating as 0.4.1 with 3 workers, 118 as 0.4.1 with 3 workers before one worker's report,
  595 where one worker finds another result, 126 level-reading definitions and 5 step-cache races;
  2,132 with TLC's verdict and counts where 0.4.1 differs, 308 with an error where TLC fails at
  another step or comparing other values first, and 1 with 0.4.1's error but for the order of a
  union. The first run on 078977a counted two differences, F101004647 and F102006752: step-cache
  races over a function set (`[{0} -> {1, 2}]` against its elements) that the family rule knew only
  for intervals. f821530 widens the rule, and the rerun has none.
- tlaplus/Examples (149 models up to 30 s): 149 of 149 at one worker, at `-frontier-mb 0` and at
  `-workers 4 -frontier-mb 0` against 0.4.1 at one worker, and at `-workers 4 -frontier-mb 0` against
  0.4.1 with 4 workers.
- TLC's test-model directory (423 configurations, 60 s): 417 identical in each of the four ways. The
  rest are those of earlier rounds: Github710b, an unbounded model that 0.4.1 ends in a failed 2 GB
  allocation and this build runs to the time limit; EmptySetEqAssume, where everystate fails as TLC
  1.7.4 does and 0.4.1 answered FALSE; and four or five that both time out on.
- Minds rows against 0.4.1, whole outputs apart from times: the 134 violating rows at one worker,
  `-frontier-mb 0`, `-workers 4`, `-workers 4 -frontier-mb 0` and the two `-frontier-mb 0` modes with
  no archive (the rerun), 804 of 804; send-once's four largest violating rows the same six ways, 24 of
  24; the 30 passing rows at one worker and `-frontier-mb 0` against 0.4.1 at one worker, 60 of 60,
  and at `-workers 4` and `-workers 4 -frontier-mb 0` against 0.4.1 with 4 workers, 60 of 60.

## Speed 1, fix 1: the prefetch evaluated

The review of 63db6db (Gemini, `VERIFY-speed-1-result.md`) found that 7b95f6a and 97a4be6 took every
successor's fingerprint before the first was looked up, on the premise that a fingerprint is hashing
only. It is not: hashing a lazy set enumerates it (`value_word` -> `composite_word` -> `SetV::elems`),
which runs a filter's predicate. So a later successor's filter ran before an earlier successor's
invariant, its `generated`/`distinct` counts or its error, and errors there were dropped (`.ok()`):

- `TLCSet`/`TLCGet` in a later filter flipped verdicts both ways (a false pass TLC catches);
- a zero-argument definition reading the level was cached at the parent's level;
- `PrintT` and `IOExec` ran after the search had ended at a violation or an error, twice;
- `SUBSET (1..25)` was enumerated where 0.4.1 stops at the violation before it (out of memory or
  stopped, no verdict), and an interval of ten billion numbers was walked (14 s, 0.4.1: 10 ms);
- the workers hashed at the parent's `TLCGet("level")`, before `level.set(lvl + 1)`.

### The fix

A successor is fingerprinted ahead of its turn only when that evaluates nothing (8783388, 66f08c4).
`value::word_ahead` hashes a value as `value_word` does, through the same `Hasher::composite` with
`AHEAD` set, and gives up (caching nothing for that value) where it would enumerate a lazy set whose
elements are not computed yet, stream an interval of more than 2^16 numbers, or meet an operator or a
lazy function. Any other successor is fingerprinted in its turn, where 0.4.1 does, after the
successors before it, their invariants and counts. The workers set the level to the successors'
before any of their fingerprints. The first version (8783388) walked a successor to decide, then hashed
it, so a new composite value was traversed twice; on the violating Minds rows, where the prefetch saves
nothing, that cost 2 to 8% (below), and 66f08c4 decides in the hashing itself.

### Everything else this branch moved, batched or speculated

Checked for a path to `elems()`, a filter, `TLCGet`, a host call or the counts:

- 7b95f6a, the sequential prefetch, and 97a4be6, the workers': the bug, fixed.
- 582810d, the merge's prefetch of the entry 16 ahead: reads fingerprints the workers computed (u64s).
- 7c97596, a slice of at least 1 MB of a level for the workers: serializes states (`ser_state`, which
  never enumerates: a filter has no serialized form and gives up) and reads spilled batches. It can hand
  a level back to one worker earlier than before (`give_up(UNSENDABLE)` on a state it cannot
  serialize), which evaluates nothing.
- be5652a, bbaf0c2, c519757, the archive: serializes a state when it is released and decodes bytes on
  readback; a behaviour printed from it evaluates its ALIAS as 0.4.1 does when it prints one.
- 8e9ee61, a spilled batch read back once: bytes.
- 487d7b2, serializing in place: bytes.
- 078977a, the liveness preload: decodes states (no evaluation), sharing what a step left untouched as
  the search shares it. Its vector was allocated before the budget check; dfec990 checks first (the
  review's follow-up 2).
- 0cd18f6, `-no-trace`: drops the behaviour, and with it the ALIAS 0.4.1 evaluates there (documented).
- `hold`'s shared-variable mask: pointer comparisons.

### Tests

The review's repros are replay cases, in all ten modes: PrefetchWorkerLevel (P1), PrefetchTLCSetFalseFail
(P2), PrefetchTLCSetFalsePass (P3), PrefetchDefinitionLevel (P4), PrefetchEffectsAfterViolation (P5),
PrefetchPrintAfterViolation (P5b), PrefetchPrintAfterError (P6), PrefetchStatsCounts (P7),
PrefetchHugeSubset (A8, 3 GB of address space, 20 s), PrefetchEffectsAfterError (L4), and
PrefetchHugeInterval for the interval bound (5 s). All 11 fail on 63db6db and pass on the fix.
PrefetchWorkerLevel is what 0.4.1 prints with as many workers: its one worker fingerprints at the
parent's level and finds the violation, its workers do not (.3w.out, and .3w-mb0-noarch.out, the same).

`test/replay-fuzz.mjs` has a family for it (`specPrefetch`, 1 spec in 8): a first successor that
violates, fails, or reads a count, the level or a register, then successors whose filters print, run
a command, set a register, read the level, a count or a level-reading definition, fail, or enumerate a
large set (a print shows it), and sets that hash ahead. A successor holding a filter cannot be sent
between threads, so its parent goes back to the sequential search: in 2 specs in 5 with workers, a
level-reading successor equals an initial state at the successors' level only, so a worker finds it
seen and keeps the state. Since the fuzzer compares every mode with 0.4.1 at one worker, a worker that
hashes at the parent's level printed exactly that output and passed; where two runs of 0.4.1 with 3
workers agree on another verdict than its one worker, a worker mode with one worker's verdict is now a
difference.
A seed now draws its family from 16 slots, not 14, so an F number from before 40dd639 (F41006414 under
"How to reproduce", say) names another specification since.

The fuzzer, `--base` 0.4.1, in E2B copies (six modes each; `--tlc` TLC 1.7.4):

- red: on 63db6db, seed 201 (800 specifications) finds 15 differences, all in the new family, and the
  11 specifications of seeds 211 and 212 where 0.4.1's workers find another result than its one worker
  give 8 more, with workers only (the other 3 differ in counts or behaviour, not in verdict, which the
  check leaves to the rules before it); the fix (66f08c4) finds none in either.
- green: seeds 211 and 212, 10,000 specifications each, on 66f08c4: 0 different in 20,000; 15,444
  identical in all six modes. The family's 2,549 specifications: 2,538 identical in all six modes, 11
  as 0.4.1 prints them with 3 workers (all of the worker-level variant), none different.

### What the safe prefetch keeps

The same method as perf 1 (`harness/bench.ts`, one E2B copy per set, the builds in turn): 0.4.1
(875466d), 63db6db (every successor ahead), the fix (66f08c4) and the fix with no successor ahead
(66f08c4 with `row_fingerprint_ahead` answering None). Medians, seconds; the gain kept is (no prefetch
- fix) / (no prefetch - 63db6db).

Calculator, seven runs each (a noisy copy: 0.4.1 took 20.6 to 27.9 s at one worker):

| mode | 0.4.1 | 63db6db | fix | no prefetch | fix / 0.4.1 | gain kept |
|---|---:|---:|---:|---:|---:|---:|
| w1 | 24.0 | 20.5 | 21.6 | 27.3 | 0.90x | 84% |
| w1f0 | (24.0, no -frontier-mb) | 23.4 | 22.8 | 31.5 | 0.95x | 107% |
| w4 | 12.1 | 10.2 | 10.4 | 11.0 | 0.86x | 70% |
| w4f0 | (12.1, no -frontier-mb) | 10.8 | 10.7 | 11.5 | 0.89x | 113% |

In another copy, the first version (dfec990, five runs): 0.4.1 17.9 s, 63db6db 16.7 s, the fix 17.6 s,
no prefetch 21.3 s at one worker (80%); 11.8, 10.4, 10.6 and 11.9 s with 4 workers (86%). At one worker
the fix took about 1 s more than 63db6db in each of three copies (medians 17.6 against 16.7, 19.9
against 18.0, 21.6 against 20.5 s), in the two copies of dfec990 in their fastest runs too (17.4 to 18.5
s against 16.4 to 16.9 s); with 4 workers there is no gap. Not explained: on the profiling builds the
two take the same time within the spread (18.4 to 20.2 s against 18.8 to 21.1 s, three runs each) and
the same profile, `Checker::search` 35.4% against 35.2%, `row_fingerprint` 2.92% against
`row_fingerprint_ahead` 2.85%, so the gate is not where it goes; E2B gives `perf stat` no hardware
counters. Calculator has one integer variable: every successor is fingerprinted ahead with either build.

The 134 violating Minds rows, the totals of each row's median of three runs:

| mode | 0.4.1 | 63db6db | fix | no prefetch | fix / 0.4.1 | rows over 1.2x 0.4.1 |
|---|---:|---:|---:|---:|---:|---:|
| w1 | 93.4 | 95.1 | 94.5 | 95.6 | 1.01x | 0 |
| w1f0 | (93.4) | 109.1 | 109.3 | 111.1 | 1.17x | 7 (63db6db: the same rows) |
| w4 | 37.4 | 34.9 | 34.3 | 35.1 | 0.92x | 0 |
| w4f0 | (37.4) | 40.5 | 40.0 | 41.7 | 1.07x | 1 |

The 30 larger passing rows, the same way (three copies):

| mode | 0.4.1 | 63db6db | fix | no prefetch | fix / 0.4.1 | rows over 1.2x 0.4.1 |
|---|---:|---:|---:|---:|---:|---:|
| w1 | 303.2 | 303.1 | 303.1 | 308.2 | 1.00x | 0 |
| w1f0 | (303.2) | 368.4 | 368.2 | 367.5 | 1.21x | 12 (63db6db: the same rows) |
| w4 | 147.4 | 139.9 | 141.9 | 143.0 | 0.96x | 0 |
| w4f0 | (147.4) | 184.3 | 183.2 | 185.9 | 1.24x | 10 |

On the Minds rows the prefetch saves nothing to speak of (63db6db, the fix and no prefetch within 2% of
each other in every mode): their fingerprint sets stay in the caches, where Calculator's 768 MB table
misses on almost every lookup. The first version (8783388, measured as dfec990), which walked a
successor to decide and then hashed it, cost 2 to 8% on the larger violating rows (96.4 s against 98.7 s
in total at one worker; connector-leader mutant_take_per_run 11.03 -> 11.70 s, invited-friend
nudge_ask_window 2.04 -> 2.20 s, runs not overlapping); 66f08c4 takes 63db6db's time on them (10.85
against 10.82 s, 2.03 against 2.08 s). Peak RSS: the same as 63db6db's within 1% in every mode. The rows
over 1.2x of 0.4.1 at `-frontier-mb 0` are those of perf 1, over on 63db6db too.

### Same results

- `npm test` on 66f08c4: 47 of 47 node tests, community 21 of 21 (FiniteSetsExtTests blocked, as
  listed), workers 27 of 27, replay 81 of 81 in each of its ten modes, membership 2832 of 2832.
  dfec990 passed the same.
- Minds rows against 0.4.1, whole outputs apart from times (`rows-diff.ts`), on dfec990: the 134
  violating rows at one worker, `-frontier-mb 0`, `-workers 4`, `-workers 4 -frontier-mb 0` and the two
  `-frontier-mb 0` modes with no archive, 804 of 804; the 30 passing rows at one worker and
  `-frontier-mb 0` against 0.4.1 at one worker, 60 of 60, and with 4 workers against 0.4.1 with 4
  workers, 60 of 60; send-once's four largest violating rows the same six ways, 24 of 24. 66f08c4 the
  same: 804 of 804, 60 of 60, 60 of 60 and 24 of 24.
- The fuzzer, above.

## How to reproduce

```sh
cargo build --profile profiling --features memstats --target-dir target-mem
EVERYSTATE_MEM_STATS=1 target-mem/profiling/everystate -frontier-mb 2048 -workers 4 -config M.cfg M.tla
EVERYSTATE_PAR_DEBUG=1 everystate -frontier-mb 0 -workers 4 ...   # the summary line counts spilled bytes
RS=base/everystate RS2=new/everystate node scripts/bench.mjs --skip tlc,wasm,node,bun   # two builds, back to back
node test/replay.mjs --bin target/release/everystate   # traces of dropped states against 0.4.1's
node test/replay.mjs --update --bin <0.4.1 binary>     # rewrite the expected outputs (0.4.1 rejects -frontier-mb)
node test/replay.mjs --update --bin <0.4.1 binary> --case NewCase   # write one
node test/replay-fuzz.mjs --base <0.4.1 binary> --bin target/release/everystate --n 12500 --seed 41 --jobs 8 --tlc <tlc>
node test/replay-fuzz.mjs --base <0.4.1 binary> --seed 41 --from 6291 --n 1 --keep dir   # F41006414 again
node test/replay.mjs --update --mode mb0 --ext dropped.out --bin <this build> --case NewCase   # one mode's output
node test/membership.mjs --bin target/release/everystate   # membership against TLC's recorded verdicts
EVERYSTATE_TRACE_TIMEOUT=0 everystate M.tla   # a violation of dropped states without its new search
EVERYSTATE_TRACE_MB=1 everystate M.tla        # ... the new search out of memory
```

`<tlc>` is a command that takes TLC's arguments, such as `java -cp tla2tools.jar tlc2.TLC -workers 1`.

## Release minds-0.4.1.1

`release/minds-1` merges `fix/except-key-type` (which holds `fix/tlc-parity`) and then this branch
onto 875466d. The one conflict in code was membership in `src/value.rs` (sets of records, tuples and
sequences, and intervals). It keeps this branch's reading of a string as the tuple of its characters
and except-key-type's rule that a value TLC converts to no record or tuple fails. That rule also
covers a function over Nat, Int or STRING, where this branch had answered FALSE; TLC 1.7.4 fails on
all six such cells. Test data moved with it: four parity cells left `esRejects` (a string in
`{1} \X {2}` or Seq({1}) now answers as TLC does). A record in a filter held in a state now fails as
TLC's does, from except-key-type's record comparison; `("a" :> 1)` there fails where TLC answers
FALSE, because everystate holds it as that record. That is a refusal, listed in membership.tsv.

The merge's checks, on E2B copies against 0.4.1 at one worker:

- `npm test`: 47 of 47 (with the parity grid's 35,346 cells), community 21 of 21, workers 27 of 27,
  replay 70 of 70, membership 2832 of 2832.
- `test/replay-fuzz.mjs`, seeds 81 and 82, 6,000 specifications each: 0 different.
- Minds rows in the four ways: 134 violating rows 536 of 536, 30 passing rows 120 of 120,
  send-once's four largest violating rows 16 of 16.
- tlaplus/Examples (149 models up to 30 s): 149 of 149 in each of the four ways.
- TLC's test-model directory (423 configurations, 60 s): 416 or 417 identical. The rest are timeouts
  (Github710b, and Calculator at `-frontier-mb 0`, 55 to 58 s on this branch alone too) and
  EmptySetEqAssume, a model for TLC 1.8 (it imports TLCExt). There, everystate now fails on
  `{<<>>} = [{} -> Nat]` as TLC 1.7.4 does, where 0.4.1 answered FALSE; except-key-type alone does
  the same.
