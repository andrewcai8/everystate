#!/usr/bin/env node
// Differential fuzzing of traces of states that are no longer held, against everystate 0.4.1, which held
// every state. Each random specification is aimed at what a rebuilt trace can get wrong: a VIEW or
// SYMMETRY that leaves variables out, so that a rebuilt state must be told from others with the same
// view; lazy sets (SUBSET, \X, [D -> R], record sets, intervals, filters, unions and differences of
// them) shared through a LET or a definition across successors and also written as their elements, so
// that equal values are represented differently; ToString and PrintT on them, which print the
// representation; action properties, invariants and guards that enumerate them, which fill the caches a
// value carries; TLCGet and TLCSet, and TLCSet("exit", TRUE) on a branch that only a wrong state takes.
// The whole output (verdict, counts, every trace state and action, what PrintT printed, exit status),
// apart from times and the worker count, must be the one 0.4.1 prints with one worker, in every mode of
// test/replay.mjs: one worker, every state spilled (-frontier-mb 0), 3 workers on every level, the trace
// from a new search (EVERYSTATE_REBUILD=rerun), and the last two with every state spilled.
//
// usage: node test/replay-fuzz.mjs --base <0.4.1 binary> [--bin <binary>] [--n 1000] [--seed 1]
//          [--from I] [--jobs N] [--timeout SEC] [--keep DIR] [--print]
//   specification I of seed S is F<S * 1000003 + I>; --from starts at I (to run one again: --n 1)
//   --print writes the specification of seed --seed (an index of 0) and stops.
// A specification whose output under 0.4.1 is not the same twice is counted apart, not compared, and so
// is one that differs only with workers where 0.4.1 with the same workers prints the same: 0.4.1's own
// workers can differ from its one worker (a definition is cached in each thread when first evaluated, so
// a set filter that reads TLCGet("level") is enumerated at another level in a worker, and which thread
// does it first is a race).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';

const args = process.argv.slice(2);
const opt = (n, d) => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : d; };
const here = import.meta.dirname;
const BASE = opt('--base') && path.resolve(opt('--base'));
const BIN = path.resolve(opt('--bin', path.resolve(here, '../target/release/everystate')));
const N = Number(opt('--n', 1000)), SEED = Number(opt('--seed', 1)), FROM = Number(opt('--from', 0)), JOBS = Number(opt('--jobs', Math.max(1, os.cpus().length >> 1)));
const TIMEOUT = Number(opt('--timeout', 20)) * 1000;
const par = { EVERYSTATE_PAR_MIN: '1', EVERYSTATE_PAR_CHUNK: '1' };
const MODES = [
  ['1 worker', [], {}],
  ['-frontier-mb 0', ['-frontier-mb', '0'], {}],
  ['3 workers', ['-workers', '3'], par],
  ['rerun', [], { EVERYSTATE_REBUILD: 'rerun' }],
  ['3 workers -frontier-mb 0', ['-workers', '3', '-frontier-mb', '0'], par],
  ['rerun -frontier-mb 0', ['-frontier-mb', '0'], { EVERYSTATE_REBUILD: 'rerun' }],
];

function rng(seed) { // mulberry32
  let a = seed >>> 0;
  const next = () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const int = n => Math.floor(next() * n);
  return { int, pick: xs => xs[int(xs.length)], chance: p => next() < p, shuffle: xs => { const a = [...xs]; for (let i = a.length - 1; i > 0; i--) { const j = int(i + 1); [a[i], a[j]] = [a[j], a[i]]; } return a; } };
}

// ---- values, to write a lazy set out as its elements ----
// A number or a string, or { k: 's' | 't' | 'r' | 'f', ... }: a set (elements sorted by key, no
// duplicates), a tuple, a record, a function.
const key = v => JSON.stringify(v);
const mkset = es => { const m = new Map(es.map(e => [key(e), e])); return { k: 's', e: [...m.keys()].sort().map(k => m.get(k)) }; };
const range = (lo, hi) => Array.from({ length: Math.max(0, hi - lo + 1) }, (_, i) => lo + i);
const subsets = es => es.reduce((acc, e) => acc.concat(acc.map(s => [...s, e])), [[]]).map(mkset);
const fcns = (dom, rng) => dom.reduce((acc, d) => acc.flatMap(f => rng.map(v => [...f, [d, v]])), [[]]).map(ps => ({ k: 'f', e: ps }));
function tla(v) {
  if (typeof v === 'number') return String(v);
  if (typeof v === 'string') return JSON.stringify(v);
  if (v.k === 's') return `{${v.e.map(tla).join(', ')}}`;
  if (v.k === 't') return `<<${v.e.map(tla).join(', ')}>>`;
  if (v.k === 'r') return `[${v.e.map(([n, x]) => `${n} |-> ${tla(x)}`).join(', ')}]`;
  return v.e.length ? `(${v.e.map(([d, x]) => `${tla(d)} :> ${tla(x)}`).join(' @@ ')})` : '<<>>';
}

// ---- the specification ----
// x drives the behaviour and is always in the view; y holds the sets; z marks the successors whose sets
// are enumerated (by the action property, the invariant or a guard); w, when there is one, is a second
// payload the view also leaves out.
function spec(r, name) {
  // Half the specifications have the shape a wrong or lost trace needs (nothing else enumerates the set
  // the successors share, nothing order-dependent keeps every state, the successor that enumerates it
  // comes first); the other half are drawn freely.
  const focus = r.chance(0.5);
  const sym = r.chance(0.15);
  // the base of a lazy set, sometimes depending on the state (then a LET over it is not a constant): its
  // text and its elements at a value of x (null: not written out)
  const base = () => sym
    ? r.pick([['P', null], ['{CHOOSE p \\in P : TRUE}', null], ['(P \\cup {})', null]])
    : r.pick([['{0, 1}', () => [0, 1]], ['{1, 2}', () => [1, 2]], ['{x % 3, 1}', x => [...new Set([x % 3, 1])].sort()], ['(0..1)', () => [0, 1]],
      ['{"a", "b"}', () => ['a', 'b']], ['{}', () => []], ['{x % 4}', x => [x % 4]], ['(1..(x % 3 + 1))', x => range(1, x % 3 + 1)]]);
  const preds = [['Cardinality(e) > 0', e => e.e.length > 0], ['TRUE', () => true], ['TLCGet("level") > 1', null], ['e # {}', e => e.e.length > 0], ['Cardinality(e) # 1', e => e.e.length !== 1]];
  // a set as a lazy value: { t: its text, v: x => its elements, or null }
  const lazy = () => {
    const [b, bv] = base();
    const of = f => x => { if (!bv) return null; const v = f(bv(x), x); return v && v.e.length <= 64 ? v : null; };
    const [pt, pf] = r.pick(preds);
    const lo = r.int(3), hi = 1 + r.int(4), k = r.int(3);
    return r.pick([
      { t: `SUBSET ${b}`, v: of(e => mkset(subsets(e))) },
      { t: `SUBSET ${b}`, v: of(e => mkset(subsets(e))) },
      { t: `(${b}) \\X {0, 1}`, v: of(e => mkset(e.flatMap(a => [0, 1].map(c => ({ k: 't', e: [a, c] }))))) },
      { t: `[${b} -> {0, 1}]`, v: of(e => mkset(fcns(e, [0, 1]))) },
      { t: `[f : ${b}, g : {0, 1}]`, v: of(e => mkset(e.flatMap(a => [0, 1].map(c => ({ k: 'r', e: [['f', a], ['g', c]] }))))) },
      sym ? { t: `SUBSET ${b}`, v: () => null } : { t: `${lo}..${hi}`, v: () => mkset(range(lo, hi)) },
      sym ? { t: `[${b} -> {0, 1}]`, v: () => null } : { t: `x..x + ${k}`, v: x => mkset(range(x, x + k)) },
      { t: `{e \\in SUBSET ${b} : ${pt}}`, v: pf ? of(e => mkset(subsets(e).filter(pf))) : () => null },
      { t: `{e \\in [${b} -> {0, 1}] : ${r.pick(['TRUE', 'TLCGet("level") > 1'])}}`, v: () => null },
      { t: `(SUBSET ${b}) \\cup {{}}`, v: of(e => mkset(subsets(e))) },
      { t: `(SUBSET ${b}) \\ {{}}`, v: of(e => mkset(subsets(e).filter(s => s.e.length))) },
      { t: `UNION {SUBSET ${b}, {{}}}`, v: of(e => mkset(subsets(e))) },
      { t: `SUBSET SUBSET ${b}`, v: of(e => e.length <= 2 ? mkset(subsets(subsets(e))) : null) },
    ]);
  };
  // the same set written another way: its elements most often (no evaluation touches the lazy set then)
  const written = (s, v) => {
    const other = r.pick([`{v : v \\in ${s}}`, `{v \\in ${s} : TRUE}`, `${s} \\cap ${s}`, s]);
    return v && r.chance(focus ? 0.9 : 0.75) ? tla(v) : other;
  };
  const nv = r.chance(0.3) ? 4 : 3;
  const vars = nv === 4 ? ['x', 'y', 'z', 'w'] : ['x', 'y', 'z'];
  const vt = `<<${vars.join(', ')}>>`;
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, Sequences, TLC'];
  if (sym) L.push('CONSTANT P');
  L.push(`VARIABLES ${vars.join(', ')}`);
  // definitions shared by every successor (a top-level constant is evaluated once per thread)
  const defs = [];
  const nd = r.int(3);
  for (let i = 0; i < nd; i++) {
    const d = lazy();
    defs.push({ t: `D${i}`, v: () => d.v(0) });
    L.push(`D${i} == ${d.t.replaceAll(/\bx\b/g, '0')}`);
  }
  const anySet = () => (defs.length && r.chance(0.4)) ? r.pick(defs) : lazy();
  const width = r.chance(0.1) ? 1100 : r.pick([0, 0, 1, 3, 20, 200]);
  const warm = defs.length && r.chance(0.3) ? ` /\\ Cardinality(${r.pick(defs).t}) >= 0` : '';
  const initW = nv === 4 ? ` /\\ w = ${r.chance(0.5) ? '{}' : anySet().t}` : '';
  L.push(`Init == x \\in 0..${width} /\\ y = ${r.chance(0.8) ? '{}' : anySet().t} /\\ z = 0${initW}${warm}`);
  // the branch: from x = width, successors with the same view and the set shared, or written out
  const B = width;
  let s0 = anySet();
  // (a filter makes the state be kept; an interval is told from its elements by the fingerprint too)
  for (let i = 0; focus && i < 8 && /\{e \\in|\.\./.test(s0.t); i++) s0 = anySet();
  const s0v = s0.v(B);
  const shared = r.chance(0.7);
  const keepW = nv === 4 ? (r.chance(0.5) ? ' /\\ w\' = w' : ` /\\ w' = ${r.pick(['s', '{}', written('s', s0v)])}`) : '';
  // the order that hid a wrong state before: a successor that enumerates the set, one that holds it, one
  // that holds its elements
  const first = [
    `(x' = ${B} /\\ z' = 1 /\\ y' = s${keepW})`,
    `(x' = ${B + 1} /\\ z' = 0 /\\ y' = s${keepW})`,
    `(x' = ${B + 1} /\\ z' = 0 /\\ y' = ${written('s', s0v)}${keepW})`,
  ];
  const more = [];
  if (r.chance(0.3)) more.push(`(x' = ${B + 1} /\\ z' = 1 /\\ y' = s${keepW})`);
  if (r.chance(0.2)) more.push(`(x' = ${B + 1} /\\ z' = 0 /\\ y' = ${lazy().t}${keepW})`);
  if (r.chance(0.2)) more.push(`(x' = ${B + 1} /\\ z' = 0 /\\ y' = ${written('s', s0v)}${keepW})`);
  const succ = focus || r.chance(0.5) ? [...first, ...r.shuffle(more)] : r.shuffle([...first, ...more]);
  const s0t = s0.t;
  const guard = r.pick(focus ? ['', ' /\\ PrintT(<<"branch", s>>)', ' /\\ TLCGet("level") >= 0'] : ['', '', ' /\\ \\E e \\in s : TRUE', ' /\\ Cardinality(s) >= 0', ' /\\ PrintT(<<"branch", s>>)', ' /\\ TLCGet("level") >= 0']);
  const branch = shared
    ? [`  \\/ /\\ x = ${B}`, `     /\\ LET s == ${s0t}`, `        IN /\\ TRUE${guard}`, `           /\\ \\/ ${succ.join('\n              \\/ ')}`]
    : [`  \\/ /\\ x = ${B}${guard.replaceAll(/\bs\b/g, `(${s0t})`)}`, `     /\\ \\/ ${succ.map(t => t.replaceAll(/\bs\b/g, `(${s0t})`)).join('\n        \\/ ')}`];
  const steps = [...branch];
  // the other initial states go nowhere (they stutter, or end in states of their own)
  if (width > 0) steps.push(`  \\/ /\\ x < ${B} /\\ x' = ${r.pick(['x', `x + ${B + 1000}`, `${B + 1000}`])} /\\ y' = ${r.chance(0.8) ? '{}' : 'y'} /\\ z' = ${r.chance(0.7) ? '0' : '1'}${nv === 4 ? " /\\ w' = w" : ''}`);
  if (width > 0) steps.push(`  \\/ /\\ x > ${B + 999} /\\ x' = x /\\ y' = y /\\ z' = z${nv === 4 ? " /\\ w' = w" : ''}`);
  // then a chain that reads how y is represented, to a violation (or not)
  const len = 1 + r.int(3);
  let at = B + 1;
  for (let k = 0; k < len; k++) {
    const look = r.pick([
      '', '',
      ` /\\ ToString(y) = ToString(${r.chance(0.5) ? s0t.replaceAll(/\bx\b/g, String(B)) : 'y'})`,
      ` /\\ PrintT(<<"at", x, y>>)`,
      ` /\\ (IF ToString(y) = ToString(${s0t.replaceAll(/\bx\b/g, String(B))}) THEN TRUE ELSE TLCSet("exit", TRUE))`,
      ` /\\ (\\A e \\in y : TRUE)`,
      focus ? '' : ` /\\ TLCSet(1, x)`,
      ` /\\ (IF ToString(y) # ToString(${s0t.replaceAll(/\bx\b/g, String(B))}) THEN TLCSet(2, 1) ELSE TRUE)`,
    ]);
    const ny = r.pick(['y', 'y', '{}', lazy().t.replaceAll(/\bx\b/g, String(at))]);
    const nw = nv === 4 ? ` /\\ w' = ${r.pick(['w', '{}'])}` : '';
    if (look.includes('y') && ny !== 'y' && r.chance(0.3)) {
      // a second branch: whether the next step can be taken depends on the representation
      steps.push(`  \\/ /\\ x = ${at}${look} /\\ x' = ${at + 1} /\\ y' = ${ny} /\\ z' = 0${nw}`);
      steps.push(`  \\/ /\\ x = ${at} /\\ x' = ${at + 50} /\\ y' = {} /\\ z' = 0${nw}`);
    } else {
      steps.push(`  \\/ /\\ x = ${at}${look} /\\ x' = ${at + 1} /\\ y' = ${ny} /\\ z' = 0${nw}`);
    }
    at++;
  }
  const end = at;
  const stutterEnd = r.chance(0.8);
  if (stutterEnd) steps.push(`  \\/ /\\ x \\in {${end}, ${end + 49}} /\\ UNCHANGED ${vt}`);
  L.push('Next ==', ...steps);
  // the view leaves y (and w) out, or keeps a part of them
  const view = r.pick(focus ? ['x', '<<x, z>>'] : ['x', 'x', '<<x, z>>', '<<x, Cardinality(y) > 1>>', '<<x, y>>']);
  L.push(`View == ${view}`);
  const props = [];
  if (focus || r.chance(0.6)) props.push(['ActProp', `[][z' = 1 => \\E a \\in y' : TRUE]_${vt}`]);
  if (r.chance(0.15)) props.push(['ActPrint', `[][z' = 1 => PrintT(<<"act", y'>>)]_${vt}`]);
  if (!focus && r.chance(0.1)) props.push(['ActReg', `[][TLCSet(3, x)]_${vt}`]);
  for (const [n, d] of props) L.push(`${n} == ${d}`);
  const inv = [`x # ${r.chance(0.8) ? end : end + 5}`];
  if (r.chance(0.5)) inv.push(r.pick(['z = 1 => \\A a \\in y : TRUE', 'z = 1 => Cardinality(y) >= 0', `z = 1 => \\E a \\in ${defs.length ? r.pick(defs).t : 'SUBSET {1}'} : TRUE`]));
  if (r.chance(0.1)) inv.push('PrintT(<<"inv", x, y>>)');
  if (!focus && r.chance(0.05)) inv.push('TLCSet(4, x)');
  if (r.chance(0.05)) inv.push(`x # ${B + 1} \\/ TLCGet("level") < 100`);
  L.push(`Inv == ${inv.map(i => `(${i})`).join(' /\\ ')}`);
  if (r.chance(0.15)) L.push(`Alias == [x |-> x, y |-> y, shown |-> ToString(y)${r.chance(0.3) ? ', lvl |-> TLCGet("level")' : ''}]`);
  if (sym) L.push('Perms == Permutations(P)');
  L.push('====');
  const cfg = [];
  if (sym) cfg.push('CONSTANT P = {p1, p2}');
  cfg.push('INIT Init', 'NEXT Next');
  if (!sym || r.chance(0.6)) cfg.push('VIEW View');
  if (sym) cfg.push('SYMMETRY Perms');
  for (const [n] of props) cfg.push(`PROPERTY ${n}`);
  cfg.push('INVARIANT Inv');
  if (L.some(l => l.startsWith('Alias =='))) cfg.push('ALIAS Alias');
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: stutterEnd || r.chance(0.5) ? [] : ['-deadlock'] };
}

// ---- running ----
const norm = (s, dir) => s.split(dir).join('DIR').replace(/\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/g, 'T').replace(/with \d+ workers? on \d+ cores/, 'with W')
  .replace(/Finished in \d+\w*( \d+\w+)?/, 'Finished in').replace(/\(([\d,]+) s\/min\)|\(([\d,]+) ds\/min\)/g, '(R)')
  .replace(/^The search continues with 1 worker instead of \d+: .*\n/m, '').replace(/clock = \d+/g, 'clock = T');
function run(bin, dir, name, flags, env) {
  return new Promise(resolve => {
    const p = spawn(bin, [...flags, '-config', `${name}.cfg`, `${name}.tla`], { cwd: dir, env: { ...process.env, ...env } });
    let out = '';
    p.stdout.on('data', d => { out += d; });
    p.stderr.on('data', d => { out += d; });
    const t = setTimeout(() => p.kill('SIGKILL'), TIMEOUT);
    p.on('close', (code, sig) => { clearTimeout(t); resolve({ out: norm(out, dir) + `exit ${code ?? sig}\n`, timedOut: sig === 'SIGKILL' }); });
  });
}

if (args.includes('--print')) {
  const s = spec(rng(SEED), `F${SEED}`);
  process.stdout.write(s.tla + '---- cfg\n' + s.cfg + (s.flags.length ? `---- flags ${s.flags.join(' ')}\n` : ''));
  process.exit(0);
}
if (!BASE) throw new Error('--base <everystate 0.4.1> is required');
const keep = opt('--keep', '');
const root = keep || fs.mkdtempSync(path.join(os.tmpdir(), 'replay-fuzz-'));
fs.mkdirSync(root, { recursive: true });
const tally = { same: 0, diff: 0, timeout: 0, unstable: 0, workers: 0 }, outcomes = {}, diffs = [];
async function one(i) {
  const seed = SEED * 1000003 + i, name = `F${seed}`, s = spec(rng(seed), name);
  const dir = path.join(root, name);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, `${name}.tla`), s.tla);
  fs.writeFileSync(path.join(dir, `${name}.cfg`), s.cfg);
  const want = await run(BASE, dir, name, s.flags, {});
  if (want.timedOut) { tally.timeout++; fs.rmSync(dir, { recursive: true, force: true }); return; }
  const verdict = (want.out.match(/^Error: (.*)$/m)?.[1] ?? (want.out.includes('No error has been found') ? 'no error' : 'other')).replace(/\d+/g, 'N');
  outcomes[verdict] = (outcomes[verdict] ?? 0) + 1;
  const bad = [];
  for (const [label, flags, env] of MODES) {
    const got = await run(BIN, dir, name, [...s.flags, ...flags], env);
    if (got.out !== want.out) bad.push([label, got.out]);
  }
  if (bad.length) {
    const again = await run(BASE, dir, name, s.flags, {});
    if (again.out !== want.out) { tally.unstable++; return; }
    if (bad.every(([label]) => label.startsWith('3 workers'))) {
      // (which thread first evaluates such a definition is a race in 0.4.1 too: up to three tries)
      const seen = [];
      for (let k = 0; k < 3 && !bad.every(([, out]) => seen.includes(out)); k++) seen.push((await run(BASE, dir, name, [...s.flags, '-workers', '3'], par)).out);
      if (bad.every(([, out]) => seen.includes(out))) {
        tally.workers++;
        fs.writeFileSync(path.join(dir, 'base-3-workers.out'), seen.join('----\n'));
        console.log(`AS-0.4.1-WITH-WORKERS ${dir}`);
        if (!keep) fs.rmSync(dir, { recursive: true, force: true });
        return;
      }
    }
    tally.diff++;
    diffs.push(`DIFF ${dir} with ${bad.map(b => b[0]).join(', ')}`);
    fs.writeFileSync(path.join(dir, 'base.out'), want.out);
    for (const [label, out] of bad) fs.writeFileSync(path.join(dir, `${label.replaceAll(/[^a-z0-9]+/gi, '_')}.out`), out);
    console.log(diffs.at(-1));
    return;
  }
  tally.same++;
  if (!keep) fs.rmSync(dir, { recursive: true, force: true });
}
let next = 0;
await Promise.all(Array.from({ length: JOBS }, async () => { while (next < N) await one(FROM + next++); }));
console.log(`replay-fuzz: ${N} specifications from seed ${SEED}${FROM ? ` and index ${FROM}` : ''} (bin ${BIN}, base ${BASE}): ${tally.same} identical in all ${MODES.length} modes, ${tally.diff} different, ${tally.timeout} timed out under 0.4.1, ${tally.unstable} not the same twice under 0.4.1, ${tally.workers} different only with workers and there as 0.4.1 with 3 workers`);
console.log(`0.4.1 outcomes: ${JSON.stringify(outcomes)}`);
if (!keep && !tally.diff) fs.rmSync(root, { recursive: true, force: true });
process.exit(tally.diff ? 1 : 0);
