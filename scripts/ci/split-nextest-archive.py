#!/usr/bin/env python3
"""把 cargo nextest list --message-format json 的测试二进制均衡分成 N 组。

供 CI 按二进制拆分 nextest archive 使用：每组产出一份 filterset 与清单，
并硬校验「并集 == 全集、两两互斥、用例总数守恒、每组非空」，防止拆包漏测造成假绿。
"""
import argparse
import json
import sys
from pathlib import Path


def escape_equality(value: str) -> str:
    """nextest filterset =string 匹配器的转义（目录分隔符/右括号/逗号/反斜杠）。"""
    out = []
    for ch in value:
        if ch in ('\\', '/', ')', ','):
            out.append('\\' + ch)
        else:
            out.append(ch)
    return ''.join(out)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument('--list-json', required=True, help='cargo nextest list --message-format json 输出')
    ap.add_argument('--shards', type=int, required=True, help='分片数')
    ap.add_argument('--out-dir', required=True, help='输出目录（filterset 与 manifest）')
    args = ap.parse_args()

    if args.shards < 1:
        print('::error::shards 必须 >= 1', file=sys.stderr)
        return 1

    data = json.loads(Path(args.list_json).read_text(encoding='utf-8'))
    suites = data.get('rust-suites') or {}
    if not suites:
        print('::error::nextest list 输出缺少 rust-suites，拒绝生成空分片', file=sys.stderr)
        return 1

    # 以 binary-id 为唯一键，用例数作为负载均衡权重（LPT 贪心：大包先放最轻桶）
    items = sorted(
        ((bid, len(suite.get('testcases') or {})) for bid, suite in suites.items()),
        key=lambda x: (-x[1], x[0]),
    )
    buckets: list[list[str]] = [[] for _ in range(args.shards)]
    loads = [0] * args.shards
    for bid, count in items:
        idx = min(range(args.shards), key=lambda i: (loads[i], i))
        buckets[idx].append(bid)
        loads[idx] += count

    # 硬校验：并集 == 全集、无重复、用例总数守恒、每桶非空
    total_cases = sum(c for _, c in items)
    all_ids = {bid for bid, _ in items}
    seen: set[str] = set()
    for bucket in buckets:
        for bid in bucket:
            if bid in seen:
                print(f'::error::二进制 {bid} 出现在多个分片，拒绝继续', file=sys.stderr)
                return 1
            seen.add(bid)
    if seen != all_ids:
        missing = sorted(all_ids - seen)
        print(f'::error::分片漏掉二进制 {missing[:10]}，拒绝继续', file=sys.stderr)
        return 1
    if sum(loads) != total_cases:
        print('::error::分片用例总数与全集不守恒，拒绝继续', file=sys.stderr)
        return 1
    if any(not bucket for bucket in buckets):
        print('::error::存在空分片，拒绝继续', file=sys.stderr)
        return 1

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    manifest = []
    for i, bucket in enumerate(buckets, 1):
        expr = ' | '.join(f'binary_id(={escape_equality(bid)})' for bid in bucket)
        (out_dir / f'shard-{i}.filterset').write_text(expr, encoding='utf-8')
        (out_dir / f'shard-{i}.json').write_text(
            json.dumps({'shard': i, 'binaries': bucket, 'test_count': loads[i - 1]}, ensure_ascii=False, indent=2),
            encoding='utf-8',
        )
        manifest.append({'shard': i, 'binaries': len(bucket), 'test_count': loads[i - 1]})
        print(f'分片 {i}/{args.shards}: {len(bucket)} 个二进制, {loads[i - 1]} 个用例')
    (out_dir / 'manifest.json').write_text(
        json.dumps({'total_binaries': len(all_ids), 'total_cases': total_cases, 'shards': manifest}, ensure_ascii=False, indent=2),
        encoding='utf-8',
    )
    print(f'SHARD_SPLIT_OK total_binaries={len(all_ids)} total_cases={total_cases} shards={args.shards}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
