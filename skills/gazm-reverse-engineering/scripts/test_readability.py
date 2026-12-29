"""Regression cases for the portable listing review."""
import tempfile
from pathlib import Path
import unittest

from readability import scan, compare


class Review(unittest.TestCase):
    def items(self,source,cpu='6502'):
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/'game.gazm'
            path.write_text(source)
            return {item['name']:item for item in scan(path,cpu)['items']}

    def test_uppercase_review_preserves_scores(self):
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/'game.gazm'
            path.write_text('PRNT35:\n    rts\nNWRING:\n    rts\nPLAYER:\n    rts\nIRQ:\n    rts\nCTRL equ $20\n')
            report=scan(path,'6809',{'player'})
            self.assertEqual(report['overall_score'],scan(path,'6809')['overall_score'])
            self.assertEqual({i['name'] for i in report['items'] if any(x['points']==0 for x in i['issues'])},{'PRNT35','NWRING'})

    def test_local_joins_and_reference_count(self):
        result=self.items("""tick:
    jsr sub_1200
    rts

sub_1200:
    lda #$30
    beq !skip_1240
    lda ptr_004a
!skip_1240:
    rts
""")
        self.assertEqual(len(result),2)
        block=result['sub_1200']
        self.assertEqual(block['kind'],'Routine')
        self.assertEqual(block['references'],[2])
        self.assertEqual(block['instructions'],4)
        self.assertEqual([x['lines'] for x in block['issues'][-3:]],[[9],[8],[6]])

    def test_data_is_not_code(self):
        items=self.items(''';;; Palette by stage.
colours:
    db $12,$08,$06
    db "sub_0010 ; colours"
;;; Current colour index.
colour_index:   rmb 1
''' )
        self.assertEqual(items['colours']['kind'],'Table')
        self.assertEqual(items['colours']['score'],100)
        self.assertEqual(items['colours']['uses'],0)
        self.assertEqual(items['colour_index']['kind'],'Variable')

    def test_z80(self):
        items=self.items(""";;; Object position.
actor_pos: defs 2
tick:
    ld a,(ix+12)
    ld (actor_pos),a
    ld a,(actor_pos)
    call nz,draw
    ret

draw:
    ret
""",'z80')
        self.assertEqual(items['actor_pos']['score'],100)
        self.assertEqual(items['actor_pos']['references'],[5,6])
        self.assertEqual(items['draw']['kind'],'Routine')
        self.assertIn([4],[x['lines'] for x in items['tick']['issues']])

    def test_reach_changes_priority_only(self):
        items=self.items('''zp_0043: rmb 1
zp_0044: rmb 1
tick:
    lda zp_0043
    sta zp_0044
    inc zp_0043
    rts
''')
        a,b=items['zp_0043'],items['zp_0044']
        self.assertEqual(a['score'],b['score'])
        self.assertGreater(a['priority'],b['priority'])

    def test_ordinary_arithmetic_and_symbolic_offsets(self):
        item=self.items(''';;; Read a row.
read_row:
    lda #11 * ROW_BYTES
    adc #$01
    lda patterns + 1,x
    rts
''')['read_row']
        self.assertEqual(item['issues'],[])

    def test_compare_requires_explicit_rename(self):
        old=dict(project='a',cpu='6502',items=[dict(name='sub_1212',score=5)])
        new=dict(project='a',cpu='6502',items=[dict(name='draw_map',score=80)])
        self.assertEqual(compare(old,new,{})['changes'],[])
        self.assertEqual(compare(old,new,{'sub_1212':'draw_map'})['changes'][0]['new'],80)
        with self.assertRaises(ValueError):
            compare(old,dict(new,cpu='z80'),{})

    def test_temp_storage_is_valid_but_use_deserves_review(self):
        items=self.items('temp_ptr_0: rmb 2\nlookup:\n    lda (temp_ptr_0),y\n    rts\n')
        self.assertEqual(items['temp_ptr_0']['score'],75)
        self.assertIn([3],[i['lines'] for i in items['lookup']['issues']])

    def test_overall_and_top_five(self):
        with tempfile.TemporaryDirectory() as d:
            path=Path(d)/'game.gazm'
            path.write_text(''.join(f'temp_{i}: rmb 1\n' for i in range(6))+';;; A frame counter.\nframe: rmb 1\n')
            report=scan(path,'6502')
            self.assertEqual(report['overall_score'],78.6)
            self.assertEqual(report['item_count'],7)
            self.assertEqual([x['rank'] for x in report['top_five']],[1,2,3,4,5])
            self.assertEqual(report['top_five'][0]['score'],75)

if __name__=='__main__':
    unittest.main()
