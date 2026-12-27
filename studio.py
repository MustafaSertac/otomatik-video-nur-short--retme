"""Stüdyoyu tek komutla kurar ve başlatır: python studio.py"""
import hashlib
import os
import secrets
import shutil
import socket
import subprocess
import sys
import time
import urllib.request
import webbrowser
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BACK, FRONT, VENV = ROOT / 'backend', ROOT / 'frontend', ROOT / 'backend' / '.venv'
PYTHON = VENV / ('Scripts/python.exe' if os.name == 'nt' else 'bin/python')
SKIP = {'node_modules', '.next', 'next-env.d.ts', 'tsconfig.tsbuildinfo'}


def digest(*paths):
    """Yalnız değişen parçayı yeniden kurmak için içerik özeti."""
    value = hashlib.sha256()
    for path in paths:
        files = [path] if path.is_file() else sorted(p for p in path.rglob('*') if p.is_file())
        for file in files:
            value.update(str(file.relative_to(ROOT)).encode() + file.read_bytes())
    return value.hexdigest()


def step(mark, value, label, *commands):
    if mark.is_file() and mark.read_text() == value:
        return
    print(label, flush=True)
    for command, cwd in commands:
        subprocess.run([str(c) for c in command], cwd=cwd, check=True)
    mark.write_text(value)


def busy(port):
    with socket.socket() as probe:
        probe.settimeout(.5)
        return probe.connect_ex(('127.0.0.1', port)) == 0


def services():
    """Veritabanını ve ses deposunu Docker'da başlatır; ilk çalıştırmada .env parolalarını üretir."""
    env = ROOT / '.env'
    text = env.read_text(encoding='utf-8') if env.is_file() else (ROOT / '.env.example').read_text(encoding='utf-8')
    lines = text.splitlines()
    for name, value in {'POSTGRES_PASSWORD': secrets.token_urlsafe(24), 'REDIS_PASSWORD': secrets.token_urlsafe(24), 'MINIO_ACCESS_KEY': 'video-ekibi',
                        'MINIO_SECRET_KEY': secrets.token_urlsafe(24)}.items():
        at = next((i for i, line in enumerate(lines) if line.startswith(name + '=')), None)
        if at is None:
            lines.append(f'{name}={value}')
        elif lines[at] == name + '=':
            lines[at] += value
    if lines != text.splitlines() or not env.is_file():
        env.write_text('\n'.join(lines) + '\n', encoding='utf-8')
    docker = shutil.which('docker')
    if not docker or subprocess.run([docker, 'info'], capture_output=True).returncode:
        sys.exit('Docker çalışmıyor. Docker Desktop uygulamasını açın, hazır olunca yeniden deneyin.')
    print('Veritabanı ve ses deposu başlatılıyor', flush=True)
    if subprocess.run([docker, 'compose', 'up', '-d', '--wait', '--quiet-pull'], cwd=ROOT).returncode:
        sys.exit('Veritabanı veya ses deposu başlatılamadı. Yukarıdaki iletiyi kontrol edin.')


def main():
    if sys.version_info < (3, 10):
        sys.exit('Python 3.10 veya üstü gerekli.')
    node, npm = shutil.which('node'), shutil.which('npm')
    if not node or not npm:
        sys.exit('Node.js 20.9 veya üstü gerekli: https://nodejs.org')
    for port in (8000, 3000):
        if busy(port):
            sys.exit(f'{port} numaralı bağlantı noktası kullanımda. Stüdyo zaten açık olabilir: http://localhost:3000')
    services()
    os.environ['NEXT_TELEMETRY_DISABLED'] = '1'
    if not PYTHON.is_file():
        print('Python ortamı oluşturuluyor', flush=True)
        subprocess.run([sys.executable, '-m', 'venv', VENV], check=True)
    step(VENV / '.kurulum', digest(BACK / 'requirements.txt'), 'Python paketleri kuruluyor',
         ([PYTHON, '-m', 'pip', 'install', '-q', '--disable-pip-version-check', '-r', 'requirements.txt'], BACK))
    step(FRONT / 'node_modules' / '.kurulum', digest(FRONT / 'package-lock.json'), 'Panel paketleri kuruluyor',
         ([npm, 'ci', '--no-fund', '--no-audit'], FRONT))
    sources = [p for p in sorted(FRONT.iterdir()) if p.name not in SKIP]
    next_bin = FRONT / 'node_modules' / 'next' / 'dist' / 'bin' / 'next'
    step(FRONT / '.next' / '.kurulum', digest(*sources), 'Panel derleniyor', ([node, next_bin, 'build'], FRONT))

    running = []
    try:
        running.append(subprocess.Popen([str(PYTHON), '-m', 'uvicorn', 'app.main:app', '--app-dir', str(BACK),
                                         '--host', '127.0.0.1', '--port', '8000', '--log-level', 'warning'], cwd=ROOT))
        running.append(subprocess.Popen([node, str(next_bin), 'start', '-H', '127.0.0.1', '-p', '3000'], cwd=FRONT))
        for _ in range(120):
            if any(p.poll() is not None for p in running):
                sys.exit('Stüdyo başlatılamadı. Yukarıdaki iletiyi kontrol edin.')
            try:
                urllib.request.urlopen('http://127.0.0.1:3000/api/status', timeout=2).close()
                break
            except OSError:
                time.sleep(.5)
        else:
            sys.exit('Stüdyo zamanında yanıt vermedi.')
        print('\nStüdyo hazır: http://localhost:3000   Kapatmak için Ctrl+C', flush=True)
        if '--no-browser' not in sys.argv:
            webbrowser.open('http://localhost:3000')
        while all(p.poll() is None for p in running):
            time.sleep(1)
        sys.exit('Stüdyonun bir parçası beklenmedik biçimde kapandı.')
    except KeyboardInterrupt:
        print('Kapatılıyor')
    finally:
        for process in running:
            if process.poll() is None:
                process.terminate()
        for process in running:
            try:
                process.wait(8)
            except subprocess.TimeoutExpired:
                process.kill()


if __name__ == '__main__':
    main()
