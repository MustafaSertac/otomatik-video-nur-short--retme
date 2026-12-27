"""Hugging Face ses arşivini indirir: backend/.venv/Scripts/python backend/arsiv.py"""
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding='utf-8')
sys.path.insert(0, str(Path(__file__).resolve().parent))

from app import db  # noqa: E402
from app.modules import hub  # noqa: E402

if __name__ == '__main__':
    db.init()
    hub.run()
