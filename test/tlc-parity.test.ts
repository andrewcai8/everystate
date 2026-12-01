// Behaviour pinned against Java TLC 1.7.4 (the TLA+ tools release that prints "TLC2 Version 2.19"): how SANY
// reads a prefix operator inside a chain of infix operators, and which comparisons of values of different
// kinds TLC evaluates and which it rejects. The expected verdicts live in test/tlc-parity/*.json and were
// recorded from the jar by scripts/tlc-parity.mjs, so this test needs no Java.
//
// The rule: everystate may refuse what TLC evaluates (its user then falls back to TLC), but it never answers
// where TLC refuses, since that answer can let a model pass that TLC rejects.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const here = import.meta.dirname;
const bin = process.env.EVERYSTATE_BIN ?? path.resolve(here, '../target/release/everystate');
const fixtures = path.join(here, 'tlc-parity');
const load = (name: string) => JSON.parse(fs.readFileSync(path.join(fixtures, name), 'utf8'));
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'tlc-parity-'));

function run(cwd: string, args: string[]): Promise<string> {
  return new Promise((resolve) => {
    execFile(bin, args, { cwd, encoding: 'utf8', maxBuffer: 1 << 24 }, (_err, stdout, stderr) => resolve(stdout + stderr));
  });
}

// Run `jobs` through `fn` with a fixed number of workers, each with a directory of its own.
async function pool<T, R>(jobs: T[], width: number, fn: (job: T, dir: string) => Promise<R>): Promise<R[]> {
  const out: R[] = new Array(jobs.length);
  let next = 0;
  await Promise.all(
    Array.from({ length: width }, async (_, w) => {
      const dir = path.join(scratch, `w${w}`);
      fs.mkdirSync(dir, { recursive: true });
      while (next < jobs.length) {
        const i = next++;
        out[i] = await fn(jobs[i], dir);
      }
    }),
  );
  return out;
}

interface ValueFixture {
  spec: string; // the module, with EXPR for the expression
  cfg: string;
  values: Record<string, string>;
  exprs: Record<string, string>; // A and B are the operands
  baseValues: Record<string, string>; // kinds only baseExprs use
  baseExprs: Record<string, string>; // A out of `bases`, B out of every kind
  bases: string[];
  applyAt: Record<string, string>; // base -> the argument a shape's C stands for
  tlc: Record<string, string>; // "expr|A|B" -> printed result, or "error"
  esRejects: string[]; // where TLC answers and everystate fails
}

const fx: ValueFixture = load('values.json');

// What `PrintT(<<"R", expr>>)` prints, or "error" when the assumption cannot be evaluated.
async function printed(expr: string, dir: string): Promise<string> {
  fs.writeFileSync(path.join(dir, 'Q.tla'), fx.spec.replace('EXPR', () => expr));
  fs.writeFileSync(path.join(dir, 'Q.cfg'), fx.cfg);
  const out = await run(dir, ['-workers', '1', '-nowarning', '-deadlock', '-metadir', path.join(dir, 'm'), 'Q']);
  const m = /^<<"R", (.*)>>$/m.exec(out);
  if (m) return m[1];
  assert.match(out, /^Error: Evaluating assumption/m, `no verdict for ${expr}:\n${out}`);
  return 'error';
}

// ---- precedence: SANY's operator stack ----

// `Test == <expr>` parses, or SANY (and everystate) stops with "Precedence conflict between ops". A semantic
// error, such as an operator the spec leaves undefined, says nothing about parsing; any other parse error is a
// difference from SANY.
test('precedence: prefix and infix operators nest as SANY nests them', async () => {
  const expected: Record<string, 'ok' | 'conflict'> = load('precedence.json');
  const exprs = Object.keys(expected);
  const got = await pool(exprs, 8, async (expr, dir) => {
    fs.writeFileSync(
      path.join(dir, 'P.tla'),
      `---- MODULE P ----\nEXTENDS Integers\nVARIABLE x\na == 1\nb == 2\nc == 3\nTest == ${expr}\nInit == x = 1\nNext == x' = x\n====\n`,
    );
    fs.writeFileSync(path.join(dir, 'P.cfg'), 'INIT Init\nNEXT Next\n');
    const out = JSON.parse(await run(dir, ['-json', '-deadlock', '-metadir', path.join(dir, 'm'), 'P']));
    if (out.kind !== 'parse') return 'ok';
    return /Precedence conflict/.test(out.message) ? 'conflict' : `parse error (${out.message})`;
  });
  const wrong = exprs.flatMap((e, i) => (got[i] === expected[e] ? [] : [`${e}: SANY ${expected[e]}, everystate ${got[i]}`]));
  assert.deepEqual(wrong, []);
});

test('precedence: expressions without a conflict group as in TLC and evaluate to its value', async () => {
  const expected: Record<string, string> = load('grouping.json');
  const exprs = Object.keys(expected);
  const got = await pool(exprs, 4, printed);
  assert.deepEqual(Object.fromEntries(exprs.map((e, i) => [e, got[i]])), expected);
});

test('precedence: the case the connector-frames model needs', async () => {
  const dir = path.join(scratch, 'frames');
  fs.mkdirSync(dir, { recursive: true });
  fs.copyFileSync(path.join(fixtures, 'PrecUnion.tla'), path.join(dir, 'PrecUnion.tla'));
  fs.writeFileSync(path.join(dir, 'PrecUnion.cfg'), 'INIT Init\nNEXT Next\n');
  const out = await run(dir, ['-deadlock', '-metadir', path.join(dir, 'm'), 'PrecUnion']);
  assert.match(out, /No error has been found/);
});

// ---- values of different kinds ----

test('values: no comparison TLC rejects gets an answer, and one TLC evaluates gets its answer or a listed error', async () => {
  const keys = Object.keys(fx.tlc);
  const got = await pool(keys, 8, (key, dir) => {
    const [e, a, b] = key.split('|');
    const kinds = { ...fx.values, ...fx.baseValues };
    return printed((fx.exprs[e] ?? fx.baseExprs[e]).replace(/\b[ABC]\b/g, (t) => (t === 'C' ? fx.applyAt[a] : `(${kinds[t === 'A' ? a : b]})`)), dir);
  });
  const rejects = new Set(fx.esRejects);
  const accepted: string[] = [];
  const wrong: string[] = [];
  keys.forEach((key, i) => {
    const want = fx.tlc[key];
    if (want === 'error') {
      if (got[i] !== 'error') accepted.push(`${key}: TLC rejects it, everystate answers ${got[i]}`);
    } else if (got[i] === 'error') {
      if (!rejects.has(key)) wrong.push(`${key}: TLC answers ${want}, everystate fails; list it in esRejects or fix it`);
    } else if (got[i] !== want) {
      wrong.push(`${key}: TLC ${want}, everystate ${got[i]}`);
    } else if (rejects.has(key)) {
      wrong.push(`${key}: listed in esRejects but answered as TLC does; drop it from the list`);
    }
  });
  assert.deepEqual(accepted, []);
  assert.deepEqual(wrong, []);
});

// Whole model runs: TLC's verdict with its state count or trace length, or an evaluation error where the model
// relies on TLC 1.7.4 reading a string beside a tuple as the tuple of its characters (gone in TLC 1.8). The
// Huge_* models hold or build a set of about 1,000,000 elements: TLC 1.7.4 builds an enumerated set an element at
// a time and fails past 1,000,000 (TLCGlobals.setBound), wherever it builds one; it never builds SUBSET S or an
// interval to fingerprint or compare it, and iterates a set without building it (value.rs, `SET_BOUND`).
test('values: whole models give TLC\'s verdict, or are refused where one set mixes strings and tuples', async () => {
  const models: Record<string, { tlc: string; es: 'tlc' | 'error' }> = load('models.json');
  const names = Object.keys(models);
  const got = await pool(names, 4, async (name, dir) => {
    for (const ext of ['tla', 'cfg']) fs.copyFileSync(path.join(fixtures, 'models', `${name}.${ext}`), path.join(dir, `${name}.${ext}`));
    const out = await run(dir, ['-workers', '1', '-deadlock', '-metadir', path.join(dir, 'm'), name]);
    const states = /(\d+) distinct states found/.exec(out)?.[1];
    if (/No error has been found/.test(out)) return `ok ${states}`;
    const inv = /Invariant (\S+) is violated/.exec(out);
    if (inv) return `invariant ${inv[1]} trace ${(out.match(/^State \d+: /gm) ?? []).length}`;
    return /Parsing or semantic analysis failed/.test(out) ? 'parse error' : /^Error:/m.test(out) ? 'error' : 'unknown';
  });
  const want = Object.fromEntries(names.map((n) => [n, models[n].es === 'tlc' ? models[n].tlc : 'error']));
  assert.deepEqual(Object.fromEntries(names.map((n, i) => [n, got[i]])), want);
});

test.after(() => fs.rmSync(scratch, { recursive: true, force: true }));
