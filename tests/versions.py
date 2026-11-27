"""Real stored versions, authorization, accounting, exports and cache revocation."""
import io, json, secrets, unittest, urllib.parse, zipfile
from PIL import Image
from integration import Client, initialize, BASE

class Versions(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE != 'http://localhost:18080': raise RuntimeError('Use the isolated test deployment.')
  cls.admin,_=initialize(); cls.creds={'name':'Version fixture','email':f'versions-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'}
  s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds); assert s==200,r; cls.owner=r['id']; cls.client=Client(); assert cls.client.request('/api/v1/auth/login','POST',cls.creds)[0]==200
 @classmethod
 def tearDownClass(cls):
  assert cls.client.request('/api/v1/account','DELETE',{'password':cls.creds['password'],'confirmation':cls.creds['email']})[0]==200
 def call(self,path,method='GET',data=None,status=200):
  s,r,_=self.client.request(path,method,data);self.assertEqual(s,status,r);return r
 def upload(self,visibility='private'):
  s,r,_=self.client.upload(visibility=visibility);self.assertEqual(s,200,r);return r
 def version(self,parent,color='red',data=None,status=200):
  if data is None:
   f=io.BytesIO();Image.new('RGB',(80,40),color).save(f,'PNG');data=f.getvalue()
  s,r,_=self.client.upload(name='edited.png',data=data,endpoint=f'/api/v1/images/{parent}/versions');self.assertEqual(s,status,r);return r
 def path(self,v):
  p=urllib.parse.urlsplit(v['url']);return p.path+'?'+p.query
 def test_01_versions_keep_original_and_gallery_count_and_have_distinct_caches(self):
  parent=self.upload();path='/i/'+parent['id']+'.png';original=self.client.request(path,raw=True)[1]
  count=self.call('/api/v1/stats')['summary']['images'];storage=self.call('/api/v1/stats')['summary']['storage']
  red=self.version(parent['id']);blue=self.version(parent['id'],'blue')
  rows=self.call('/api/v1/images/'+parent['id']+'/versions');self.assertEqual(len(rows),2);self.assertNotIn('storage_key',rows[0]);self.assertEqual(rows[0]['metadata']['exif'],{})
  stats=self.call('/api/v1/stats')['summary'];self.assertEqual(stats['images'],count);self.assertEqual(stats['storage'],storage+sum(v['size'] for v in rows))
  for v,color in [(red,(255,0,0)),(blue,(0,0,255))]:
   for suffix in ['', '&w=20']:
    s,b,h=self.client.request(self.path(v)+suffix,raw=True);self.assertEqual(s,200);im=Image.open(io.BytesIO(b));self.assertEqual(im.getpixel((0,0))[:3],color);self.assertEqual(im.width,20 if suffix else 80)
   self.assertEqual(Client().request(self.path(v))[0],404)
  self.assertEqual(self.client.request(path,raw=True)[1],original)
  wrong=self.upload();self.call(f'/i/{wrong["id"]}.png?version={red["id"]}',status=404)
  self.assertEqual(self.admin.request('/api/v1/images/'+parent['id']+'/versions')[0],404)
  self.assertEqual(self.admin.upload(endpoint='/api/v1/images/'+parent['id']+'/versions')[0],404)
 def test_02_share_and_visibility_revocation_precede_etag_and_cached_versions(self):
  parent=self.upload();v=self.version(parent['id']);url=self.path(v)+'&w=32'
  share=self.call('/api/v1/shares','POST',{'image_id':parent['id'],'expires_hours':24});token=urllib.parse.parse_qs(urllib.parse.urlsplit(share['url']).query)['share'][0];shared=url+'&share='+token
  anon=Client();s,b,h=anon.request(shared,raw=True);self.assertEqual(s,200);etag=h['ETag'];self.assertEqual(anon.request(shared,headers={'If-None-Match':etag},raw=True)[0],304)
  self.call('/api/v1/shares/'+share['id'],'DELETE');self.assertEqual(anon.request(shared,headers={'If-None-Match':etag},raw=True)[0],404)
  self.call('/api/v1/images/'+parent['id'],'PATCH',{'visibility':'unlisted'});self.assertEqual(anon.request(url,raw=True)[0],200)
  self.call('/api/v1/images/'+parent['id'],'PATCH',{'visibility':'private'});self.assertEqual(anon.request(url,headers={'If-None-Match':etag},raw=True)[0],404)
  self.call('/api/v1/images/'+parent['id'],'DELETE');self.assertEqual(self.client.request(url,raw=True)[0],404)
  self.call('/api/v1/images/'+parent['id'],'PATCH',{'restore':True});self.assertEqual(self.client.request(url,raw=True)[0],200)
  self.call(f'/api/v1/images/{parent["id"]}/versions/{v["id"]}','DELETE');self.assertEqual(self.client.request(url,headers={'If-None-Match':etag},raw=True)[0],404)
 def test_03_export_contains_actual_version_bytes_and_private_metadata(self):
  parent=self.upload();v=self.version(parent['id']);s,b,h=self.client.request('/api/v1/account/archive',raw=True);self.assertEqual(s,200,b[:100]);archive=zipfile.ZipFile(io.BytesIO(b))
  versions=json.loads(archive.read('versions.json'));self.assertIn(v['id'],[x['id'] for x in versions]);body=archive.read(f'versions/{parent["id"]}/{v["id"]}.png');self.assertEqual(body,self.client.request(self.path(v),raw=True)[1]);self.assertNotIn('storage_key',versions[0])
  export=self.call('/api/v1/account/export');self.assertIn(v['id'],[x['id'] for x in export['image_versions']])
 def test_04_version_storage_counts_against_upload_and_reservation_quota(self):
  parent=self.upload();f=io.BytesIO();Image.frombytes('RGB',(600,600),secrets.token_bytes(600*600*3)).save(f,'PNG');v=self.version(parent['id'],data=f.getvalue());used=self.call('/api/v1/stats')['summary']['storage']
  s,r,_=self.admin.request('/api/v1/admin/users/'+self.owner,'PATCH',{'quota':used+100});self.assertEqual(s,200,r)
  try:
   self.version(parent['id'],data=f.getvalue(),status=413)
   self.call('/api/v1/uploads','POST',{'filename':'reserved.png','size':500,'options':{}},status=429)
   self.assertEqual(self.client.upload(data=f.getvalue())[0],413)
   self.call(f'/api/v1/images/{parent["id"]}/versions/{v["id"]}','DELETE');self.assertLess(self.call('/api/v1/stats')['summary']['storage'],used-1000000)
  finally:self.admin.request('/api/v1/admin/users/'+self.owner,'PATCH',{'quota':1073741824})
 def test_05_invalid_and_empty_versions_are_rejected(self):
  parent=self.upload();self.version(parent['id'],data=b'not an image',status=400)
  self.call('/i/'+parent['id']+'.png?version=invalid',status=400)
  self.version(parent['id'],data=b'',status=400)

if __name__=='__main__':unittest.main(verbosity=2)
