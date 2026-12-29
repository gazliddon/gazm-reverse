import tempfile
import unittest
from pathlib import Path
from readability import review


class ProjectReview(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root/'gazm.toml').write_text('''[vars]
DIR="src"
[[targets]]
name="game"
cpu="Cpu6809"
project-file="$(DIR)/main.s"
[[targets]]
name="sound"
cpu="Cpu6800"
project-file="sound.s"
''')
        (self.root/'src').mkdir()
        (self.root/'src/main.s').write_text("""main:
    jsr draw
    .include 'draw.s'
    include "draw.s"
""")
        (self.root/'src/draw.s').write_text('draw:\n    rts\n')
        (self.root/'sound.s').write_text('audio:\n    rts\n')

    def test_auto_and_target(self):
        game, lines = review(self.root)
        self.assertEqual(game['cpu'], '6809')
        self.assertEqual(lines.count('draw:'), 1)
        item = next(i for i in game['items'] if i['name']=='draw')
        self.assertEqual((item['file'],item['source_line']), ('src/draw.s',1))
        audio,_ = review(self.root/'gazm.toml',target='sound')
        self.assertEqual((audio['cpu'],audio['item_count']),('6800',1))
        self.assertEqual(review(self.root,exclude=['draw.s'])[0]['item_count'],1)

    def test_conflicts_and_missing_files(self):
        with self.assertRaises(ValueError):
            review(self.root,cpu='6502')
        with self.assertRaises(ValueError):
            review(self.root,target='bad')
        (self.root/'src/draw.s').unlink()
        with self.assertRaisesRegex(ValueError,'missing include'):
            review(self.root)

    def test_single_target(self):
        config=self.root/'other.toml'
        config.write_text('[opts]\ncpu="CpuJagrisc"\nproject-file="sound.s"\n')
        self.assertEqual(review(config)[0]['cpu'],'jrisc')
