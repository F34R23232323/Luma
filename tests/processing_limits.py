"""Run the real isolated worker binary with reduced budgets; verify shared cache admission."""
import io,json,os,pathlib,subprocess,tempfile,unittest
from PIL import Image
from integration import initialize,BASE

class ProcessingLimits(unittest.TestCase):
 def test_01_real_child_rejects_input_output_frame_and_byte_budgets(self):
  with tempfile.TemporaryDirectory(prefix='luma-process-limits-') as directory:
   root=pathlib.Path(directory);root.chmod(0o777)
   source=Image.frombytes('RGB',(128,128),os.urandom(128*128*3));source.save(root/'input.png')
   frames=[Image.new('RGBA',(16,16),'red'),Image.new('RGBA',(16,16),'blue')];frames[0].save(root/'input.gif',save_all=True,append_images=frames[1:],duration=100,loop=0)
   for file in root.iterdir(): file.chmod(0o644)
   for budget,query,file,expected in [({'input_pixels':100},{},'input.png',False),({'output_pixels':100},{'w':20,'h':20},'input.png',False),({'max_frames':1},{},'input.gif',False),({'gif_max_frames':1},{'format':'gif'},'input.gif',False),({'gif_pixels':256},{'format':'gif'},'input.gif',False),({'output_bytes':1024},{},'input.png',False),({'output_pixels':100},{'w':10,'h':10},'input.png',True)]:
    result=subprocess.run(['docker','run','--rm','--network','none','--memory','256m','--cpus','1','--cap-drop','ALL','-v',directory+':/fixture:rw','-e','LUMA_PROCESSING_LIMITS='+json.dumps(budget),'luma-api','process','/fixture/'+file,'/fixture/output',json.dumps(query),'transform'],capture_output=True,text=True,timeout=30)
    self.assertEqual(result.returncode==0,expected,(budget,result.stderr[:250]))
    if not expected:self.assertIn('exceed',result.stderr.lower(),result.stderr[:250])
    if expected:self.assertEqual((json.loads(result.stdout)['width'],json.loads(result.stdout)['height']),(10,10))
 def test_02_cache_admission_evicts_before_exceeding_budget(self):
  if BASE!='http://localhost:18080':raise RuntimeError('Use isolated deployment.')
  client,_=initialize();s,im,_=client.upload();self.assertEqual(s,200)
  command=['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','api']
  try:
   # A sparse fixture exercises accounting without consuming 512 MB of host storage.
   subprocess.run(command+['truncate','-s','536870912','/data/cache/test-quota-fixture'],check=True,capture_output=True)
   s,body,_=client.request(f'/i/{im["id"]}.png?w=13',raw=True);self.assertEqual(s,200,body[:100])
   result=subprocess.run(command+['sh','-c','test ! -e /data/cache/test-quota-fixture'],capture_output=True);self.assertEqual(result.returncode,0,'Cache admitted a result without evicting the oversized fixture')
  finally:
   subprocess.run(command+['rm','-f','/data/cache/test-quota-fixture'],check=True,capture_output=True)
   client.request('/api/v1/images/'+im['id'],'DELETE')

if __name__=='__main__':unittest.main(verbosity=2)
