// Behaviour pinned against Java TLC 1.7.4 (the TLA+ tools release that prints "TLC2 Version 2.19"): how SANY
// reads a prefix operator inside a chain of infix operators, and which comparisons of values of different
// kinds TLC evaluates and which it rejects. The expected verdicts live in test/tlc-parity/*.json and were
// recorded from the jar by scripts/tlc-parity.mjs, so this test needs no Java.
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

// ---- precedence: SANY's operator stack ----

// `Test == <expr>` parses, or SANY (and now everystate) stops with "Precedence conflict between ops".
// Operators the spec leaves undefined, and constructs SANY's later passes reject, say nothing about parsing.
test('precedence: prefix and infix operators nest as SANY nests them', async () => {
  const expected: Record<string, 'ok' | 'conflict'> = load('precedence.json');
  const exprs = Object.keys(expected);
  const got = await pool(exprs, 8, async (expr, dir) => {
    fs.writeFileSync(
      path.join(dir, 'P.tla'),
      `---- MODULE P ----\nEXTENDS Integers\nVARIABLE x\na == 1\nb == 2\nc == 3\nTest == ${expr}\nInit == x = 1\nNext == x' = x\n====\n`,
    );
    fs.writeFileSync(path.join(dir, 'P.cfg'), 'INIT Init\nNEXT Next\n');
    return /Precedence conflict/.test(await run(dir, ['-deadlock', '-metadir', path.join(dir, 'm'), 'P'])) ? 'conflict' : 'ok';
  });
  const wrong = exprs.filter((e, i) => got[i] !== expected[e]).map((e) => `${e}: SANY ${expected[e]}, everystate ${got[exprs.indexOf(e)]}`);
  assert.deepEqual(wrong, []);
});

test('precedence: the case the connector-frames model needs', async () => {
  const dir = path.join(scratch, 'frames');
  fs.mkdirSync(dir, { recursive: true });
  fs.copyFileSync(path.resolve(here, '../repro/PrecUnion.tla'), path.join(dir, 'PrecUnion.tla'));
  fs.writeFileSync(path.join(dir, 'PrecUnion.cfg'), 'INIT Init\nNEXT Next\n');
  const out = await run(dir, ['-deadlock', '-metadir', path.join(dir, 'm'), 'PrecUnion']);
  assert.match(out, /No error has been found/);
});

// ---- values of different kinds ----

interface ValueFixture {
  values: Record<string, string>;
  exprs: Record<string, string>;
  tlc: Record<string, string>; // "expr|A|B" -> printed result, or "error"
  esAccepts: string[]; // where TLC fails and everystate still answers
}

const fx: ValueFixture = load('values.json');

function valueSpec(expr: string) {
  return `---- MODULE Q ----\nEXTENDS Naturals, FiniteSets, TLC\nCONSTANTS m, mt, mt2\nVARIABLE x\nASSUME PrintT(<<"R", ${expr}>>)\nInit == x = 0\nNext == UNCHANGED x\n====\n`;
}

test('values: every comparison TLC evaluates gives its answer, and one it rejects stays rejected', async () => {
  const keys = Object.keys(fx.tlc);
  const got = await pool(keys, 8, async (key, dir) => {
    const [e, a, b] = key.split('|');
    const expr = fx.exprs[e].replaceAll('A', `(${fx.values[a]})`).replaceAll('B', `(${fx.values[b]})`);
    fs.writeFileSync(path.join(dir, 'Q.tla'), valueSpec(expr));
    fs.writeFileSync(path.join(dir, 'Q.cfg'), 'INIT Init\nNEXT Next\nCONSTANTS m = m\n mt = a_x\n mt2 = b_y\n');
    const out = await run(dir, ['-workers', '1', '-nowarning', '-deadlock', '-metadir', path.join(dir, 'm'), 'Q']);
    const m = /^<<"R", (.*)>>$/m.exec(out);
    return m ? m[1] : 'error';
  });
  const accepts = new Set(fx.esAccepts);
  const wrong: string[] = [];
  keys.forEach((key, i) => {
    const want = fx.tlc[key];
    if (want !== 'error') {
      if (got[i] !== want) wrong.push(`${key}: TLC ${want}, everystate ${got[i]}`);
    } else if (accepts.has(key)) {
      if (got[i] === 'error') wrong.push(`${key}: listed in esAccepts but now an error as in TLC; drop it from the list`);
    } else if (got[i] !== 'error') {
      wrong.push(`${key}: TLC rejects it, everystate answers ${got[i]}`);
    }
  });
  assert.deepEqual(wrong, []);
});

test('values: a string met by a tuple is the tuple of its characters, tuple first', async () => {
  const dir = path.join(scratch, 'mixed');
  fs.mkdirSync(dir, { recursive: true });
  fs.copyFileSync(path.resolve(here, '../repro/MixedEq.tla'), path.join(dir, 'MixedEq.tla'));
  fs.writeFileSync(path.join(dir, 'MixedEq.cfg'), 'INIT Init\nNEXT Next\nINVARIANT Ok\n');
  const out = await run(dir, ['-deadlock', '-metadir', path.join(dir, 'm'), 'MixedEq']);
  assert.match(out, /2 distinct states found/);
  assert.match(out, /No error has been found/);
});

test.after(() => fs.rmSync(scratch, { recursive: true, force: true }));
