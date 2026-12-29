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

    def test_profile_join_preserves_scores_and_rejects_stale_lines(self):
        profile=dict(cpu='6809',target='game',tests=[dict(name='walk',cycles=5,ok=True,
            profile=[dict(file='src/draw.s',line=2,pc=4096,source='rts',hits=1,cycles=5)])])
        plain,_=review(self.root)
        linked,_=review(self.root,profile=profile,test_name='walk')
        self.assertEqual(plain['overall_score'],linked['overall_score'])
        self.assertEqual(linked['profile']['mapped'],5)
        self.assertEqual(next(i for i in linked['items'] if i['name']=='draw')['measurement']['cycles'],5)
        for key,value in [('cpu','6800'),('target','sound')]:
            with self.assertRaisesRegex(ValueError,'does not match'):
                review(self.root,profile={**profile,key:value})
        with self.assertRaisesRegex(ValueError,'exact'):
            review(self.root,profile=profile,test_name='other')
        (self.root/'src/draw.s').write_text('draw:\n    nop\n')
        with self.assertRaisesRegex(ValueError,'Stale'):
            review(self.root,profile=profile)

    def test_profile_separates_indexed_load_hint_from_6800(self):
        code=['ldd size,y','ldx screen,y','ldu save,y']
        profile=dict(cpu='6809',target='game',tests=[dict(name='draw',cycles=15,ok=True,
            profile=[dict(file='src/draw.s',line=i+2,pc=4096+2*i,source=s,hits=1,cycles=5)
                     for i,s in enumerate(code)])])
        (self.root/'src/draw.s').write_text('draw:\n    '+'\n    '.join(code))
        result,_=review(self.root,profile=profile)
        draw=next(i for i in result['items'] if i['name']=='draw')
        self.assertIn('PULU',' '.join(draw['measurement']['review']))
        profile.update(cpu='6800',target='sound')
        profile['tests'][0]['profile']=[dict(file='sound.s',line=2,pc=4096,source='rts',hits=3,cycles=15)]
        result,_=review(self.root,target='sound',profile=profile)
        self.assertNotIn('review',result['items'][0]['measurement'])
