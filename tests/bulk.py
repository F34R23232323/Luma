"""Filename, metadata erasure and exact-origin CORS integration checks."""
import io,json,secrets,subprocess,time,unittest
from PIL import Image
from integration import Client,initialize,ROOT,BASE
class Bulk(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use only the isolated luma-test deployment.')
  cls.admin,_=initialize();cls.creds={'name':'Bulk fixture','email':'bulk-'+secrets.token_hex(6)+'@example.test','password':secrets.token_urlsafe(30),'role':'user'}
  s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds);assert s==200,r
  cls.client=Client();assert cls.client.request('/api/v1/auth/login','POST',cls.creds)[0]==200
  cls.addClassCleanup(lambda:cls.client.request('/api/v1/account','DELETE',{'confirmation':cls.creds['email'],'password':cls.creds['password']}))
 def call(self,path,method='GET',data=None,status=200,client=None):
  s,r,_=(client or self.client).request(path,method,data);self.assertEqual(s,status,r);return r
 def sql(self,query):
  return subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-Atc',query],cwd=ROOT,check=True,capture_output=True,text=True).stdout.strip()
 def test_01_rename_preserves_bytes_extension_and_authorization(self):
  s,im,_=self.client.upload(name='before.png');self.assertEqual(s,200,im);path='/i/'+im['id']+'.png';before=self.client.request(path,raw=True)[1]
  renamed=self.call('/api/v1/images/'+im['id'],'PATCH',{'filename':'After.jpg','title':'After'})
  self.assertEqual(renamed['filename'],'After.png');self.assertEqual(renamed['title'],'After');self.assertEqual(self.client.request(path,raw=True)[1],before)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'filename':'no.png'},404,client=self.admin)
  for value in ['../escape.png','bad\x00name',' ','.png']:
   self.call('/api/v1/images/'+im['id'],'PATCH',{'filename':value},400)
 def test_02_metadata_and_versions_stay_erased_after_worker_and_new_version(self):
  self.call('/api/v1/uploads/defaults','PUT',{'retain_metadata':True})
  exif=Image.Exif();exif[271]='Private Camera';out=io.BytesIO();Image.new('RGB',(90,60),(160,90,30)).save(out,'JPEG',exif=exif)
  s,im,_=self.client.upload(name='private-source.jpg',data=out.getvalue());self.assertEqual(s,200,im);id=im['id'];path='/api/v1/images/'+id
  self.assertIn('Private Camera',self.call(path)['metadata']['exif']['Make'])
  s,version,_=self.client.upload(endpoint=path+'/versions');self.assertEqual(s,200,version)
  original=self.client.request('/i/'+id+'.jpg',raw=True)[1]
  self.sql("UPDATE images SET ocr_text='Private OCR' WHERE id='"+id+"'")
  cleared=self.call(path,'PATCH',{'clear_metadata':True});self.assertEqual(cleared['metadata'],{});self.assertEqual(cleared['palette'],[]);self.assertEqual(cleared['original_filename'],'');self.assertTrue(cleared['metadata_removed'])
  self.assertEqual(self.sql("SELECT ocr_text||COALESCE(perceptual_hash::text,'') FROM images WHERE id='"+id+"'"),'')
  self.assertTrue(all(v['metadata']=={} for v in self.call(path+'/versions')))
  job=self.sql("INSERT INTO jobs(image_id,kind) VALUES('"+id+"','metadata') RETURNING id").splitlines()[0]
  for _ in range(120):
   status=self.sql('SELECT status FROM jobs WHERE id='+job)
   if status in ('done','failed'):break
   time.sleep(.5)
  self.assertEqual(status,'done');self.assertEqual(self.call(path)['metadata'],{});self.assertEqual(self.call(path)['palette'],[])
  s,version,_=self.client.upload(endpoint=path+'/versions');self.assertEqual(s,200,version);self.assertTrue(all(v['metadata']=={} for v in self.call(path+'/versions')))
  self.assertEqual(self.client.request('/i/'+id+'.jpg',raw=True)[1],original)
 def test_03_exact_cors_origins_allow_tokens_without_cookie_credentials(self):
  name='luma-cors-test-'+secrets.token_hex(5)
  command=['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','run','-d','--no-deps','--name',name,'-p','127.0.0.1:18085:8080','-e','CORS_ORIGINS=https://client.example','-e','INTERNAL_HOSTS=api:8080,localhost:8080,localhost:18085','api']
  url='http://localhost:18085/api/v1/images'
  try:
   subprocess.run(command,cwd=ROOT,check=True,capture_output=True)
   for _ in range(60):
    try:
     if Client().request('http://localhost:18085/api/v1/health')[0]==200:break
    except Exception:pass
    time.sleep(.3)
   headers={'Origin':'https://client.example','Access-Control-Request-Method':'POST','Access-Control-Request-Headers':'authorization,content-type'}
   s,_,h=Client().request(url,'OPTIONS',headers=headers,raw=True);self.assertEqual(s,200);self.assertEqual(h['Access-Control-Allow-Origin'],'https://client.example');self.assertIsNone(h.get('Access-Control-Allow-Credentials'))
   s,r,h=Client().request('http://localhost:18085/api/v1/health','PUT',headers={'Origin':'https://client.example'});self.assertEqual(s,405,r);self.assertFalse(r['success']);self.assertEqual(h.get('Access-Control-Allow-Origin'),'https://client.example');self.assertIn('GET',h.get('Allow',''))
   headers['Origin']='https://client.example.attacker.test';s,_,h=Client().request(url,'OPTIONS',headers=headers,raw=True);self.assertIsNone(h.get('Access-Control-Allow-Origin'))
   token=self.call('/api/v1/account/tokens','POST',{'name':'CORS fixture','password':self.creds['password'],'scopes':['images:read'],'expires_days':1,'rate_limit':60})['token']
   s,r,h=Client().request(url,headers={'Origin':'https://client.example','Authorization':'Bearer '+token});self.assertEqual(s,200,r);self.assertEqual(h.get('Access-Control-Allow-Origin'),'https://client.example')
   s,_,h=self.client.request('http://localhost:18085/api/v1/folders','POST',{'name':'blocked'},{'Origin':'https://client.example'});self.assertEqual(s,403);self.assertEqual(h.get('Access-Control-Allow-Origin'),'https://client.example')
   s,_,h=Client().request(BASE+'/api/v1/health',headers={'Origin':'https://client.example'});self.assertIsNone(h.get('Access-Control-Allow-Origin'))
  finally:subprocess.run(['docker','rm','-f',name],capture_output=True)
if __name__=='__main__':unittest.main(verbosity=2)
