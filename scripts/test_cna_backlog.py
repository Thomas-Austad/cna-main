import unittest
from cna_backlog import rows, validate_graph,index_issues
class TestBacklog(unittest.TestCase):
    def test_inventory(self): self.assertEqual(len(rows()),145)
    def test_valid(self): validate_graph({'a':[],'b':['a']},{'a','b'})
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
