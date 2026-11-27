"""Exercise the durable worker, not just synchronous image delivery."""
import io,json,secrets,subprocess,time,unittest
from PIL import Image
from integration import Client,initialize,BASE,ROOT
class Worker(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use isolated deployment.')
  cls.admin,_=initialize();cls.creds={'name':'Worker fixture','email':f'worker-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'};s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds);assert s==200,r;cls.client=Client();assert cls.client.request('/api/v1/auth/login','POST',cls.creds)[0]==200
 @classmethod
 def tearDownClass(cls):assert cls.client.request('/api/v1/account','DELETE',{'confirmation':cls.creds['email'],'password':cls.creds['password']})[0]==200
 def test_thumbnail_jobs_finish_for_static_and_animated_sources(self):
  for animated in [False,True]:
   data=io.BytesIO();im=Image.new('RGB',(72,48),'red')
   if animated:im.save(data,'GIF',save_all=True,append_images=[Image.new('RGB',(72,48),'blue')],duration=[100,200],loop=0)
   else:im.save(data,'PNG')
   s,result,_=self.client.upload(name='worker.gif'if animated else'worker.png',data=data.getvalue());self.assertEqual(s,200,result);id=result['id'];self.assertTrue(id.isalnum())
   deadline=time.monotonic()+30;state=''
   while time.monotonic()<deadline:
    query=f"SELECT status FROM jobs WHERE image_id='{id}' AND kind='thumbnail' ORDER BY id DESC LIMIT 1"
    process=subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-At','-c',query],cwd=ROOT,capture_output=True,text=True,check=True);state=process.stdout.strip()
    if state in ['done','failed']:break
    time.sleep(.3)
   self.assertEqual(state,'done','Durable thumbnail job did not complete')
   s,body,h=self.client.request(f'/t/{id}.webp',raw=True);self.assertEqual(s,200);self.assertEqual(h['Content-Type'],'image/gif'if animated else'image/webp');self.assertEqual(Image.open(io.BytesIO(body)).n_frames,2 if animated else 1)
if __name__=='__main__':unittest.main(verbosity=2)
