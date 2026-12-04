import json
import unittest
from pathlib import Path
from cna_backlog import rows, validate_graph,index_issues

ROOT=Path(__file__).resolve().parents[1]
class TestBacklog(unittest.TestCase):
    def test_inventory(self): self.assertEqual(len(rows()),145)
    def test_valid(self): validate_graph({'a':[],'b':['a']},{'a','b'})
    def test_staged_prerequisite_is_a_leaf_node(self):
        validate_graph({'a':['P01-09A'],'b':['a']},{'a','b'},{'P01-09A'})
    def test_staged_prerequisite_edges_are_validated_without_rewriting_parents(self):
        validate_graph(
            {'P01-01': [], 'P02-01': ['P01-01']},
            {'P01-01', 'P02-01'},
            {'P01-07A', 'P02-01A'},
            {'P02-01A': ['P01-01', 'P01-07A']},
        )
        with self.assertRaises(ValueError):
            validate_graph(
                {'P01-01': [], 'P02-01': ['P02-01A']},
                {'P01-01', 'P02-01'},
                {'P02-01A'},
                {'P02-01A': ['P02-01']},
            )
    def test_unknown_staged_prerequisite_is_rejected(self):
        with self.assertRaises(ValueError):validate_graph({'a':['P01-09A']},{'a'})
    def test_only_three_circular_p02_edges_use_verified_stages(self):
        deps=json.loads((ROOT/'docs/agent/issue-drafts/dependencies.json').read_text(encoding='utf-8'))
        original=[f'P01-{n:02d}' for n in range(1,11)]
        staged=['P01-01','P01-02','P01-03','P01-04','P01-05','P01-06','P01-07A','P01-08','P01-09A','P01-10A']
        for task in ('P02-05','P02-07','P02-10'):
            self.assertEqual(deps[task],staged)
        for task in (f'P02-{n:02d}' for n in range(1,12) if n not in (5,7,10)):
            self.assertEqual(deps[task],original)
        stages=json.loads((ROOT/'docs/agent/issue-drafts/staged-prerequisites.json').read_text(encoding='utf-8'))
        for stage_id in ('P02-01A','P02-02A'):
            self.assertEqual(stages[stage_id]['prerequisites'],staged)
    def test_cycle(self):
        with self.assertRaises(ValueError):validate_graph({'a':['b'],'b':['a']},{'a','b'})
    def test_unknown(self):
        with self.assertRaises(ValueError):validate_graph({'a':['b']},{'a'})
    def test_closed_reused(self):
        x={'number':1,'title':'[P00-01] scope','body':'<!-- cna-task:P00-01 -->','state':'closed'}
        self.assertEqual(index_issues([[x]],{'P00-01'})['P00-01']['state'],'closed')
    def test_duplicate(self):
        x={'number':1,'title':'[P00-01] scope','body':''}; y=dict(x,number=2)
        with self.assertRaises(ValueError):index_issues([[x],[y]],{'P00-01'})
    def test_pull_request_ignored(self):
        self.assertEqual(index_issues([[{'pull_request':{},'title':'[P00-01] x'}]],{'P00-01'}),{})
if __name__=='__main__':unittest.main()
