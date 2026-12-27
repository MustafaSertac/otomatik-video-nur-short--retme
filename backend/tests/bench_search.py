"""Arama hızını yapay arşivle ölçer: python backend/tests/bench_search.py [satır sayısı]"""
import os
import random
import statistics
import sys
import tempfile
import time
from pathlib import Path

with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
    os.environ['VIDEO_DATA_DIR'] = tmp
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import scratch_db
    scratch_db.use()
    from app import db
    from app.modules import archive
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 100_000
    rnd = random.Random(7)
    roots = [''.join(rnd.choice('bcdğhklmnprsştvyz') + rnd.choice('aeıioöuü') for _ in range(rnd.choice((2, 3)))) for _ in range(30000)]
    weights = [1 / (i + 1) for i in range(len(roots))]
    db.init()
    began = time.perf_counter()
    for rec in range(count // 1000):
        words = iter(rnd.choices(roots, weights, k=10000))
        rows = [(i * 4.0, i * 4 + 4.0, ' '.join(next(words) for _ in range(10)), []) for i in range(1000)]
        with db.write() as conn:
            archive.store(conn, f'Ders {rec}', f'{rec}.mp3', 4000.0, 'x', rows)
    print(f'{count:,} satır ({count * 4 / 3600:,.0f} saat ses) {time.perf_counter() - began:.0f} sn içinde eklendi, '
          f"{db.connect().execute('SELECT pg_database_size(current_database()) n').fetchone()['n'] / 1e6:.0f} MB")
    db.connect().execute('VACUUM ANALYZE segments')
    for name, queries in {'nadir kelime': roots[5000:5030], 'sık kelime': roots[:10],
                          'iki kelime': [f'{a} {b}' for a, b in zip(roots[20:50], roots[100:130])],
                          'üç harfli başlangıç': [r[:3] for r in roots[:20]]}.items():
        times = []
        for q in queries:
            t = time.perf_counter()
            archive._search(archive.terms(q), 30, 0, None, None, None)  # Önbelleksiz süre ölçülür.
            times.append((time.perf_counter() - t) * 1000)
        print(f'{name:22} ortanca {statistics.median(times):7.1f} ms   en uzun {max(times):7.1f} ms')
    db.connect().close()
