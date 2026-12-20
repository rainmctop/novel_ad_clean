#!/usr/bin/env python3
"""分母审计：report 条目 → 可唯一定位集合（口径见 RECALL_SPEC.md）。"""
import argparse, json, re, sys

def parse_report(p):
    out, cur = [], None
    for line in open(p, encoding='utf-8', errors='replace'):
        s = line.strip()
        m = re.match(r'\[行(\d+)\]', s)
        if m:
            cur = int(m.group(1)); continue
        if s.startswith('删除:') and cur is not None:
            out.append((cur, s[3:].strip())); cur = None
    return out

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--report', required=True)
    ap.add_argument('--book', required=True)
    ap.add_argument('--json', required=True)
    ap.add_argument('--out', default='')
    a = ap.parse_args()
    text = open(a.book, encoding='utf-8', errors='replace').read()
    lines = text.split('\n')
    d = json.load(open(a.json))
    starts, acc = [], 0
    for ln in lines:
        starts.append(acc); acc += len(ln) + 1
    fins = []
    for l in d['lines']:
        base = starts[l['line']]
        for f in l['final_spans']:
            fins.append((base + f['start'], base + f['end']))
    rows = parse_report(a.report)
    long_rows = [(n, t) for n, t in rows if len(t) >= 8]
    uniq, excl = [], []
    for n, t in long_rows:
        pos = text.find(t)
        if pos == -1:
            excl.append((n, t, '定位失败')); continue
        if text.find(t, pos + 1) != -1:
            excl.append((n, t, '多处出现（歧义）')); continue
        a0 = len(text[:pos])
        uniq.append((n, t, a0, a0 + len(t)))
    def iou(x, y):
        lo, hi = max(x[0], y[0]), min(x[1], y[1]); i = max(0, hi - lo)
        u = (x[1]-x[0]) + (y[1]-y[0]) - i
        return i / u if u else 0
    hit = sum(1 for _, _, s, e in uniq if any(iou((s, e), f) >= 0.8 for f in fins))
    print(f'report 总条目={len(rows)} 长片段={len(long_rows)} 唯一定位={len(uniq)} 排除={len(excl)}')
    print(f'命中={hit} 分母={len(uniq)} 召回={hit/len(uniq)*100:.2f}%')
    for n, t, why in excl[:40]:
        print(f'  excl 行{n} {why}: {t[:24]}')
    if a.out:
        open(a.out, 'w', encoding='utf-8').write(
            '\n'.join(f'{n}\t{t}\t{s}\t{e}' for n, t, s, e in uniq))

if __name__ == '__main__':
    sys.exit(main())
