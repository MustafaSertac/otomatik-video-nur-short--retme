"""İki katmanlı önbellek: önce bu sürecin belleği (L1), sonra Redis (L2), en son veritabanı.

Aynı anda gelen aynı istekler tek sorguda birleşir. Redis yoksa L1 ve veritabanıyla devam edilir.
Dizin değişince sürüm artar ve eski sonuçlar artık okunmaz.
"""
import collections
import functools
import hashlib
import json
import logging
import threading
import time
from concurrent.futures import Future

import redis
from redis.backoff import NoBackoff
from redis.retry import Retry

from . import config

LOCAL_TTL = 30  # Başka bir süreç (arsiv.py) dizini değiştirirse L1 en çok bu kadar geride kalır.
SHARED_TTL = 3600
LOCAL_SIZE = 500
RETRY = 15  # Redis yanıt vermezse bu süre boyunca yeniden denenmez.

log = logging.getLogger('studio.cache')
_lock = threading.Lock()
_local = collections.OrderedDict()
_flying = {}
_generation = 0
_down_until = 0.0
_stale = False
stats = collections.Counter()


@functools.lru_cache(None)
def client():
    # Kütüphanenin yeniden denemeleri kapalı: önbellek yoksa beklemek yerine veritabanına gidilir.
    return redis.Redis(**config.REDIS, socket_connect_timeout=.3, socket_timeout=.3, retry=Retry(NoBackoff(), 0))


def _name(key):
    return f"{config.POSTGRES['dbname']}:{key}"


def _shared(work):
    """Redis işlemini dener; hata aramayı durdurmaz."""
    global _down_until, _stale
    if time.monotonic() < _down_until:
        return None
    try:
        if _stale:  # Kesinti sırasında dizin değişti: önce eski sonuçları geçersiz kıl.
            client().incr(_name('surum'))
            _stale = False
        return work(client())
    except redis.RedisError as exc:
        _down_until = time.monotonic() + RETRY
        log.warning('Redis yanıt vermiyor, önbelleksiz sürülüyor: %s', type(exc).__name__)
        return None


def _load(key, compute):
    version = _shared(lambda r: int(r.get(_name('surum')) or 0))
    name = _name(f'{version}:{key}')
    if version is not None:
        body = _shared(lambda r: r.get(name))
        if body is not None:
            stats['l2'] += 1
            return body
    stats['db'] += 1
    body = json.dumps(compute(), ensure_ascii=False, separators=(',', ':')).encode()
    if version is not None:
        _shared(lambda r: r.set(name, body, ex=SHARED_TTL))
    return body


def get(key, compute):
    """JSON'a çevrilebilir sonucu önbellekten verir, yoksa hesaplar. key: metin veya demet."""
    key = hashlib.sha256(json.dumps(key, ensure_ascii=False).encode()).hexdigest()
    with _lock:
        place = (_generation, key)
        hit = _local.get(place)
        if hit and hit[0] > time.monotonic():
            _local.move_to_end(place)
            stats['l1'] += 1
            body, flight = hit[1], None
        else:
            body, flight, leader = None, _flying.get(place), False
            if flight is None:
                flight, leader = _flying.setdefault(place, Future()), True
    if body is None and not leader:
        body = flight.result()
    elif body is None:
        try:
            body = _load(key, compute)
        except BaseException as exc:
            with _lock:
                _flying.pop(place, None)
            flight.set_exception(exc)
            raise
        with _lock:
            _flying.pop(place, None)
            if place[0] == _generation:
                _local[place] = (time.monotonic() + LOCAL_TTL, body)
                while len(_local) > LOCAL_SIZE:
                    _local.popitem(last=False)
        flight.set_result(body)
    return json.loads(body)  # Her çağıran kendi kopyasını alır.


def invalidate():
    """Dizin yazıldıktan (commit) sonra çağrılır."""
    global _generation, _stale
    with _lock:
        _generation += 1
        _local.clear()
    if _shared(lambda r: r.incr(_name('surum'))) is None:
        _stale = True
