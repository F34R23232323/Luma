"""Real public branding assets, validation, permissions and live configuration."""
import concurrent.futures,json,pathlib,secrets,subprocess,time,unittest
from integration import Client,initialize,ROOT,BASE
class Branding(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use isolated luma-test.')
  platform,_=initialize();cls.creds={'name':'Brand administrator','email':'brand-admin-'+secrets.token_hex(7)+'@example.test','password':secrets.token_urlsafe(30),'role':'admin'}
  status,result,_=platform.request('/api/v1/admin/users','POST',cls.creds);assert status==200,result
  cls.admin=Client();status,result,_=cls.admin.request('/api/v1/auth/login','POST',cls.creds);assert status==200,result
  cls.addClassCleanup(lambda:cls.admin.request('/api/v1/account','DELETE',{'confirmation':cls.creds['email'],'password':cls.creds['password']}))
  cls.original=cls.admin.request('/api/v1/admin/branding')[1]['branding'];cls.anon=Client()
 def setUp(self):self.assets=[]
 def tearDown(self):
  self.call('/api/v1/admin/branding','PUT',self.original)
  for asset in self.assets:self.admin.request('/api/v1/admin/branding/asset/'+asset,'DELETE')
 def call(self,path,method='GET',data=None,status=200,client=None,raw=False):
  s,r,_=(client or self.admin).request(path,method,data,raw=raw);self.assertEqual(s,status,r);return r
 def upload(self,kind='logo',data=None,status=200):
  s,r,_=self.admin.upload(endpoint='/api/v1/admin/branding/assets/'+kind,data=data);self.assertEqual(s,status,r)
  if s==200:self.assets.append(r['id'])
  return r
 def test_01_public_configuration_and_admin_permissions(self):
  self.assertEqual(self.call('/api/v1/branding',client=self.anon)['name'],self.original['name']);self.call('/api/v1/admin/branding',client=self.anon,status=401)
  creds={'name':'Brand member','email':'brand-'+secrets.token_hex(7)+'@example.test','password':secrets.token_urlsafe(30),'role':'user'};self.call('/api/v1/admin/users','POST',creds);member=Client();self.call('/api/v1/auth/login','POST',creds,client=member)
  try:self.call('/api/v1/admin/branding','PUT',self.original,client=member,status=403);self.call('/api/v1/admin/branding/assets',client=member,status=403)
  finally:self.call('/api/v1/account','DELETE',{'confirmation':creds['email'],'password':creds['password']},client=member)
 def test_02_live_saved_configuration_and_validation(self):
  value={**self.original,'name':'Studio Fixture','description':'<img src=x onerror=alert(1)> is plain text','default_theme':'aurora','support_url':'https://example.com/support','social_links':[{'label':'Our studio','url':'https://example.com'}]}
  self.call('/api/v1/admin/branding','PUT',value);self.assertEqual(self.call('/api/v1/branding',client=self.anon)['description'],value['description']);status=self.call('/api/v1/auth/status',client=self.anon);self.assertEqual(status['name'],'Studio Fixture');self.assertEqual(status['branding']['default_theme'],'aurora')
  for patch in [{'accent':'red;display:none'},{'default_theme':'invented'},{'support_url':'javascript:alert(1)'},{'privacy_url':'https://user:password@example.com'},{'social_links':[{'label':'Bad','url':'http://example.com'}]},{'logo':'11111111-1111-4111-8111-111111111111'}]:self.call('/api/v1/admin/branding','PUT',{**value,**patch},status=400)
 def test_03_public_normalized_assets_and_active_reference_protection(self):
  asset=self.upload();path=asset['url'];body=self.call(path,client=self.anon,raw=True);self.assertTrue(body.startswith(b'\x89PNG'))
  s,_,h=self.anon.request(path,raw=True);self.assertEqual(h['Content-Type'],'image/png');self.assertIn('public',h['Cache-Control']);self.assertEqual(self.anon.request(path,headers={'If-None-Match':h['ETag']},raw=True)[0],304)
  self.call('/api/v1/admin/branding','PUT',{**self.original,'logo':asset['id']});self.call('/api/v1/admin/branding/asset/'+asset['id'],'DELETE',status=400)
  self.call('/api/v1/admin/branding','PUT',self.original);self.call('/api/v1/admin/branding/asset/'+asset['id'],'DELETE');self.call(path,client=self.anon,status=404)
 def test_04_real_woff2_and_invalid_uploads(self):
  font=next((ROOT/'web/node_modules/@fontsource-variable/inter/files').glob('inter-latin-wght-normal.woff2'));data=font.read_bytes();asset=self.upload('font',data);self.assertEqual(self.call(asset['url'],client=self.anon,raw=True),data)
  self.upload('font',b'not a font',415);self.upload('font',b'x'*(2*1024*1024+1),413)
  self.call('/api/v1/admin/branding','PUT',{**self.original,'logo':asset['id']},status=400)
 def test_05_deletion_and_selection_cannot_create_a_dangling_reference(self):
  asset=self.upload('favicon');value={**self.original,'favicon':asset['id']}
  with concurrent.futures.ThreadPoolExecutor(max_workers=2)as pool:
   a=pool.submit(self.admin.request,'/api/v1/admin/branding','PUT',value);b=pool.submit(self.admin.request,'/api/v1/admin/branding/asset/'+asset['id'],'DELETE');statuses=[a.result()[0],b.result()[0]]
  self.assertEqual(sorted(statuses),[200,400]);saved=self.call('/api/v1/branding')['favicon']
  if saved==asset['id']:self.call(asset['url'],client=self.anon,raw=True)
 def test_06_reset_uses_operator_defaults_and_retains_assets(self):
  asset=self.upload();self.call('/api/v1/admin/branding','PUT',{**self.original,'name':'A temporary override','logo':asset['id']});reset=self.call('/api/v1/admin/branding','DELETE');self.assertNotEqual(reset['name'],'A temporary override');self.assertIsNone(reset['logo']);self.call(asset['url'],client=self.anon,raw=True)
 def test_07_operator_file_ownership_and_environment_precedence(self):
  self.call('/api/v1/admin/branding','PUT',{**self.original,'name':'Database override'})
  name='luma-branding-config-'+secrets.token_hex(5)
  cmd=['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','run','-d','--no-deps','--name',name,'-p','127.0.0.1:18082:8080','-e','BRANDING_SOURCE=file','-e','APP_NAME=Operator Studio','-e','INTERNAL_HOSTS=api:8080,localhost:8080,localhost:18082','api']
  try:
   subprocess.run(cmd,cwd=ROOT,check=True,capture_output=True)
   url='http://localhost:18082/api/v1/admin/branding'
   for _ in range(30):
    try:
     status,info,_=self.admin.request(url)
     if status==200:break
    except Exception:pass
    time.sleep(.3)
   else:self.fail('Configuration test service did not start.')
   self.assertEqual(info['source'],'file');self.assertEqual(info['branding']['name'],'Operator Studio');self.assertIn('name',info['locked_fields']);self.assertEqual(self.admin.request(url,'PUT',info['branding'])[0],400)
  finally:subprocess.run(['docker','rm','-f',name],capture_output=True)
if __name__=='__main__':unittest.main(verbosity=2)
