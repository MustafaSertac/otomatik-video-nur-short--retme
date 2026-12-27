import io
import json
import re
import unittest
from zipfile import ZipFile

from tools.package import ROOT, MANIFEST, build
from tools.subtitles import render


class Integration(unittest.TestCase):
    def test_package(self):
        data = build()
        self.assertEqual(data, (ROOT / 'video-ekibi.zip').read_bytes())
        with ZipFile(io.BytesIO(data)) as z:
            self.assertEqual(len(z.namelist()), 7)
            self.assertIsNone(z.testzip())
            for name in z.namelist():
                self.assertEqual(z.read(name), (ROOT / name).read_bytes())

    def test_custom(self):
        with ZipFile(io.BytesIO(build(['kesit', 'senaryo'], 'video'))) as z:
            agents = json.loads(z.read(MANIFEST))['agents']
            self.assertEqual([a['key'] for a in agents], ['kesit', 'senaryo'])
            self.assertEqual({a['provider'] for a in agents}, {'codex'})
            self.assertEqual(len(z.namelist()), 3)

    def test_invalid_selection(self):
        for keys in ([], ['video', 'video'], ['oops']):
            with self.assertRaises(ValueError):
                build(keys)

    def test_settings_page(self):
        page = (ROOT / 'ayarlar.html').read_text(encoding='utf-8')
        catalog = json.loads(re.search(r'id="catalog">(.*?)</script>', page, re.S)[1])
        names = {g['key']: [o['name'] for o in g['options']] for g in catalog['groups']}
        example = json.loads((ROOT / 'examples/uretim-ayarlari.json').read_text(encoding='utf-8'))
        self.assertEqual(catalog['presets'][0]['values'], example)
        for preset in catalog['presets']:
            self.assertEqual(list(preset['values']), list(names))
            for key, name in preset['values'].items():
                self.assertIn(name, names[key])

    def test_settings_rules(self):
        agents = json.loads((ROOT / MANIFEST).read_text(encoding='utf-8'))['agents']
        for agent in agents:
            if agent['key'] == 'risale':
                continue
            skill = (ROOT / agent['skills'][0] / 'SKILL.md').read_text(encoding='utf-8')
            rules = re.findall(r'[^.\n]*uretim-ayarlari\.json[^.\n]*\.', skill)
            self.assertTrue(rules, agent['key'])
            for rule in rules:
                self.assertIn(rule.strip(), agent['description'])

    def setUp(self):
        self.plan = json.loads((ROOT / 'examples/shotlist.json').read_text(encoding='utf-8'))

    def test_srt(self):
        expected = (ROOT / 'examples/tohum.srt').read_text(encoding='utf-8')
        self.assertEqual(render(self.plan), expected)

    def test_times(self):
        for start in (3.9, 4.1, -1, None, True):
            self.plan['scenes'][1]['start_sec'] = start
            with self.assertRaises(ValueError):
                render(self.plan)

    def test_duration(self):
        self.plan['duration_sec'] = 11
        with self.assertRaises(ValueError):
            render(self.plan)
