"""Dynamic album membership, private image grants and password/revocation semantics."""
import secrets,unittest,urllib.parse,io,zipfile
from PIL import Image
from integration import Client,initialize,BASE

class Albums(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use isolated deployment.')
  cls.admin,_=initialize();cls.creds={'name':'Album fixture','email':f'album-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'};s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds);assert s==200,r;cls.client=Client();assert cls.client.request('/api/v1/auth/login','POST',cls.creds)[0]==200
 @classmethod
 def tearDownClass(cls):assert cls.client.request('/api/v1/account','DELETE',{'confirmation':cls.creds['email'],'password':cls.creds['password']})[0]==200
 def call(self,path,method='GET',data=None,status=200):
  s,r,_=self.client.request(path,method,data);self.assertEqual(s,status,r);return r
 def folder(self,name,parent=None):return self.call('/api/v1/folders','POST',{'name':name,'parent_id':parent})['id']
 def upload(self,folder=None):
  s,r,_=self.client.upload(folder=folder);self.assertEqual(s,200,r);return r
 def album(self,**fields):return self.call('/api/v1/albums','POST',{'title':'Album fixture',**fields})
 def test_01_nested_folder_membership_revalidates_cached_urls_and_versions(self):
  parent=self.folder('Album parent');child=self.folder('Album child',parent);im=self.upload(child);outside=self.upload();album=self.album(folder_id=parent);alias=album['alias'];anon=Client();path=f'/i/{im["id"]}.png?album={alias}&w=30'
  public=anon.request('/api/v1/public/albums/'+alias)[1];self.assertFalse(public['locked']);self.assertEqual([i['id']for i in public['images']],[im['id']]);self.assertNotIn('metadata',public['images'][0]);self.assertEqual(anon.request(f'/i/{outside["id"]}.png?album={alias}')[0],404)
  s,b,h=anon.request(path,raw=True);self.assertEqual(s,200);etag=h['ETag'];self.assertEqual(anon.request(f'/t/{im["id"]}.webp?album={alias}',raw=True)[0],200)
  s,v,_=self.client.upload(endpoint='/api/v1/images/'+im['id']+'/versions');self.assertEqual(s,200,v);self.assertEqual(anon.request(path+'&version='+v['id'],raw=True)[0],200)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'clear_folder':True});self.assertEqual(anon.request(path,headers={'If-None-Match':etag},raw=True)[0],404);self.assertEqual(anon.request(path+'&version='+v['id'],raw=True)[0],404)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'folder_id':child});self.assertEqual(anon.request(path,raw=True)[0],200)
  self.call('/api/v1/albums/'+album['id'],'DELETE');self.assertEqual(anon.request(path,headers={'If-None-Match':etag},raw=True)[0],404)
 def test_02_password_gate_hides_metadata_and_grants_are_host_only_and_revocable(self):
  folder=self.folder('Password album');im=self.upload(folder);album=self.album(folder_id=folder,password='a protected album password',description='Private description',cover_image=im['id']);alias=album['alias'];anon=Client();endpoint='/api/v1/public/albums/'+alias
  gate=anon.request(endpoint)[1];self.assertTrue(gate['locked']);self.assertNotIn('album',gate);self.assertNotIn('images',gate);self.assertEqual(anon.request(f'/i/{im["id"]}.png?album={alias}')[0],401)
  self.assertEqual(anon.request(endpoint+'/unlock','POST',{'password':'wrong'})[0],403);s,r,h=anon.request(endpoint+'/unlock','POST',{'password':'a protected album password'});self.assertEqual(s,200,r);self.assertIn('HttpOnly',h['Set-Cookie']);self.assertNotIn('Domain=',h['Set-Cookie']);self.assertFalse(anon.request(endpoint)[1]['locked'])
  path=f'/i/{im["id"]}.gif?album={alias}';s,b,h=anon.request(path,raw=True);self.assertEqual(s,200);self.assertTrue(b.startswith(b'GIF'));etag=h['ETag']
  self.call('/api/v1/albums/'+album['id'],'DELETE');self.assertEqual(anon.request(path,headers={'If-None-Match':etag},raw=True)[0],404);self.assertEqual(anon.request(endpoint)[0],404)
 def test_03_smart_collection_membership_changes_immediately_and_cover_is_explicit(self):
  one=self.upload();two=self.upload();cover=self.upload();self.call('/api/v1/images/'+one['id'],'PATCH',{'rating':5});collection=self.call('/api/v1/collections','POST',{'name':'Rated album','rules':{'rating':4}});album=self.album(collection_id=collection['id'],cover_image=cover['id']);alias=album['alias'];anon=Client();endpoint='/api/v1/public/albums/'+alias
  self.assertEqual([i['id']for i in anon.request(endpoint)[1]['images']],[one['id']]);self.assertEqual(anon.request(f'/t/{cover["id"]}.webp?album={alias}',raw=True)[0],200)
  self.call('/api/v1/images/'+one['id'],'PATCH',{'rating':1});self.call('/api/v1/images/'+two['id'],'PATCH',{'rating':5});self.assertEqual([i['id']for i in anon.request(endpoint)[1]['images']],[two['id']]);self.assertEqual(anon.request(f'/i/{one["id"]}.png?album={alias}')[0],404)
  self.call('/api/v1/images/'+two['id'],'DELETE');self.assertEqual(anon.request(endpoint)[1]['images'],[])
  self.call('/api/v1/collections/'+collection['id'],'DELETE');self.assertEqual(anon.request(endpoint)[0],404)
 def test_04_owner_bound_management_and_target_validation(self):
  folder=self.folder('Owned album');album=self.album(folder_id=folder);self.assertFalse(any(a['id']==album['id']for a in self.admin.request('/api/v1/albums')[1]));self.assertEqual(self.admin.request('/api/v1/albums','POST',{'folder_id':folder,'title':'Not mine'})[0],404)
  self.call('/api/v1/albums','POST',{'title':'No target'},status=400);self.call('/api/v1/albums','POST',{'title':'Alias','folder_id':folder,'alias':'../../escape'},status=400)
  for row in self.call('/api/v1/albums'):self.assertNotIn('password_hash',row)
  self.assertEqual(self.admin.request('/api/v1/albums/'+album['id'],'DELETE')[0],200);self.assertEqual(Client().request('/api/v1/public/albums/'+album['alias'])[0],200)

 def test_05_public_album_pagination_does_not_repeat_or_expose_unrelated_images(self):
  policy=self.admin.request('/api/v1/admin/policy')[1]['policy']
  self.assertEqual(self.admin.request('/api/v1/admin/policy','PATCH',{**policy,'uploads_per_minute':200})[0],200)
  self.addCleanup(lambda:self.admin.request('/api/v1/admin/policy','PATCH',policy))
  folder=self.folder('Paged album');self.call('/api/v1/uploads/defaults','PUT',{'folder':folder});png=io.BytesIO();Image.new('RGB',(24,16),'blue').save(png,'PNG');archive=io.BytesIO()
  with zipfile.ZipFile(archive,'w')as z:
   for i in range(61):z.writestr(f'page-{i}.png',png.getvalue())
  status,result,_=self.client.upload(name='pagination.zip',data=archive.getvalue(),endpoint='/api/v1/uploads/archive');self.assertEqual(status,200,result);self.assertTrue(all(r['success']for r in result['results']),result);ids={r['image']['id']for r in result['results']};album=self.album(folder_id=folder);anon=Client();url='/api/v1/public/albums/'+album['alias'];first=anon.request(url)[1];second=anon.request(url+'?page=1')[1]
  self.assertEqual(len(first['images']),60);self.assertTrue(first['has_more']);self.assertEqual(len(second['images']),1);self.assertFalse(second['has_more']);self.assertEqual({i['id'] for i in first['images']+second['images']},ids)

if __name__=='__main__':unittest.main(verbosity=2)
