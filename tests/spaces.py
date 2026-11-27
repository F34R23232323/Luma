"""Folder inheritance, permissions, smart collections and real ZIP exports."""
import io,json,secrets,unittest,zipfile,subprocess,time
from pathlib import Path
from integration import Client,initialize,BASE

class Spaces(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use the isolated test deployment.')
  cls.admin,_=initialize();cls.users=[]
  for label in ['owner','member']:
   creds={'name':'Spaces '+label,'email':f'spaces-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'}
   s,r,_=cls.admin.request('/api/v1/admin/users','POST',creds);assert s==200,r;c=Client();assert c.request('/api/v1/auth/login','POST',creds)[0]==200;cls.users.append((c,creds))
  cls.client,cls.creds=cls.users[0];cls.member,cls.member_creds=cls.users[1]
 @classmethod
 def tearDownClass(cls):
  for c,creds in cls.users:
   s,r,_=c.request('/api/v1/account','DELETE',{'password':creds['password'],'confirmation':creds['email']});assert s==200,r
 def call(self,path,method='GET',data=None,status=200,client=None):
  s,r,_=(client or self.client).request(path,method,data);self.assertEqual(s,status,r);return r
 def folder(self,name,**kwargs):return self.call('/api/v1/folders','POST',{'name':name,**kwargs})['id']
 def image(self,folder=None,name='spaces.png'):
  s,r,_=self.client.upload(folder=folder,name=name);self.assertEqual(s,200,r);return self.call('/api/v1/images/'+r['id'])
 def test_01_folder_metadata_inheritance_and_override(self):
  root=self.folder('Policies',description='Team references',icon='camera',color='#123456',pinned=True,favorite=True,defaults={'tags':['projects/reference'],'format':'jpg','quality':72,'visibility':'unlisted'})
  child=self.folder('Nested',parent_id=root);im=self.image(child);self.assertEqual(im['extension'],'jpg');self.assertEqual(im['visibility'],'unlisted');self.assertEqual(im['tags'],['projects/reference'])
  self.call('/api/v1/uploads/defaults','PUT',{'use_folder_defaults':False});override=self.image(child,'override.png');self.assertEqual(override['extension'],'png');self.assertEqual(override['visibility'],'private');self.call('/api/v1/uploads/defaults','PUT',{})
  self.call('/api/v1/folders/'+root,'PATCH',{'name':'Policies renamed','parent_id':None,'color':'#abcdef','cover_image':im['id'],'retention_days':30})
  f=next(f for f in self.call('/api/v1/folders') if f['id']==root);self.assertEqual(f['color'],'#abcdef');self.assertEqual(f['cover_image'],im['id']);self.assertEqual(f['retention_days'],30);self.assertEqual(f['description'],'Team references');self.assertTrue(f['pinned']);self.assertTrue(f['favorite'])
  self.call('/api/v1/folders/'+root,'PATCH',{'name':'Cycle','parent_id':child},status=400)
  self.call('/api/v1/folders/'+root,'PATCH',{'name':'Policies renamed','parent_id':None,'clear_cover':True,'clear_retention':True});f=next(f for f in self.call('/api/v1/folders') if f['id']==root);self.assertIsNone(f['cover_image']);self.assertIsNone(f['retention_days'])
  self.call('/api/v1/folders/'+root,'PATCH',{'name':'Bad defaults','defaults':{'folder':child}},status=400)
 def test_02_permissions_cover_descendants_and_revoke_cached_media(self):
  root=self.folder('Shared');child=self.folder('Shared child',parent_id=root);im=self.image(child);url='/i/'+im['id']+'.png';thumb='/t/'+im['id']+'.webp'
  self.assertEqual(self.member.request(url,raw=True)[0],404)
  self.call('/api/v1/folders/'+root+'/permissions','POST',{'email':self.member_creds['email']})
  ids={f['id'] for f in self.call('/api/v1/folders/shared',client=self.member)};self.assertTrue({root,child}.issubset(ids))
  rows=self.call('/api/v1/folders/'+child+'/shared-images',client=self.member)['images'];self.assertEqual(rows[0]['id'],im['id']);self.assertNotIn('metadata',rows[0])
  for path in [url,thumb,url+'?w=32']:self.assertEqual(self.member.request(path,raw=True)[0],200)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'title':'Not owned'},status=404,client=self.member)
  self.call('/api/v1/folders/'+root+'/permissions','POST',{'email':self.member_creds['email'],'remove':True})
  for path in [url,thumb,url+'?w=32']:self.assertEqual(self.member.request(path,raw=True)[0],404)
  self.assertEqual(self.call('/api/v1/folders/shared',client=self.member),[])
 def test_03_smart_rules_intersect_filters_and_update_automatically(self):
  folder=self.folder('Smart rules');one=self.image(folder,'one.png');two=self.image(folder,'two.png')
  self.call('/api/v1/images/'+one['id'],'PATCH',{'rating':5,'tags':['projects/design']})
  collection=self.call('/api/v1/collections','POST',{'name':'Excellent designs','rules':{'rating':4,'tag':'projects/design'}})['id']
  def items(suffix=''):return self.call('/api/v1/images?collection='+collection+suffix)['images']
  self.assertEqual([v['id'] for v in items()],[one['id']]);self.assertEqual(items('&format=jpg'),[])
  self.call('/api/v1/images/'+two['id'],'PATCH',{'rating':4,'tags':['projects/design']});self.assertEqual(len(items()),2)
  self.assertEqual(next(c['count'] for c in self.call('/api/v1/collections') if c['id']==collection),2)
  self.call('/api/v1/collections/'+collection+'/images','POST',{'image_ids':[one['id']]},status=400)
  self.call('/api/v1/collections/'+collection,'PATCH',{'name':'Only five stars','rules':{'rating':5,'tag':'projects/design'},'description':'Automatic','pinned':True});self.assertEqual(len(items()),1)
  self.call('/api/v1/collections','POST',{'name':'Recursive','rules':{'collection':collection}},status=400)
  self.call('/api/v1/images?collection='+collection,status=404,client=self.member)
 def test_04_archives_contain_real_owned_files_and_safe_names(self):
  folder=self.folder('Export');child=self.folder('Export child',parent_id=folder);one=self.image(folder,'../traversal.png');two=self.image(child,'nested.png');collection=self.call('/api/v1/collections','POST',{'name':'Export collection'})['id'];self.call('/api/v1/collections/'+collection+'/images','POST',{'image_ids':[two['id']]})
  for route,expected in [('/folders/'+folder+'/archive',{one['id'],two['id']}),('/collections/'+collection+'/archive',{two['id']})]:
   s,body,h=self.client.request('/api/v1'+route,raw=True);self.assertEqual(s,200);self.assertEqual(h['Content-Type'],'application/zip')
   with zipfile.ZipFile(io.BytesIO(body)) as archive:
    rows=json.loads(archive.read('metadata.json'));self.assertEqual({r['id'] for r in rows},expected);self.assertNotIn('storage_key',str(rows))
    for name in archive.namelist():
     self.assertFalse(name.startswith('/'));self.assertNotIn('..',name.split('/'))
     if name.endswith('.png'):
      self.assertTrue(name.startswith('Export/'));self.assertTrue(archive.read(name).startswith(b'\x89PNG'))
   self.assertEqual(self.member.request('/api/v1'+route,raw=True)[0],404)
  s,body,_=self.client.request('/api/v1/account/archive',raw=True);self.assertEqual(s,200);self.assertTrue(zipfile.is_zipfile(io.BytesIO(body)))
 def test_05_retention_worker_and_rolling_date_rules(self):
  root=self.folder('Retention',retention_days=1);child=self.folder('Retention child',parent_id=root);old=self.image(child,'old.png');fresh=self.image(child,'fresh.png')
  result=subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-v','ON_ERROR_STOP=1','-v','image='+old['id']],input="UPDATE images SET created_at=now()-interval '2 days' WHERE id=:'image';",text=True,capture_output=True,cwd=Path(__file__).resolve().parents[1]);self.assertEqual(result.returncode,0,result.stderr)
  collection=self.call('/api/v1/collections','POST',{'name':'Today','rules':{'folder':child,'recent_days':1}})['id'];rows=self.call('/api/v1/images?collection='+collection)['images'];self.assertEqual([i['id'] for i in rows],[fresh['id']])
  self.call('/api/v1/collections','POST',{'name':'Invalid days','rules':{'recent_days':0}},status=400)
  trashed=None
  for _ in range(80):
   trashed=self.call('/api/v1/images/'+old['id'])['deleted_at']
   if trashed:break
   time.sleep(1)
  self.assertIsNotNone(trashed,'The retention worker did not trash the expired fixture');self.assertIsNone(self.call('/api/v1/images/'+fresh['id'])['deleted_at'])
if __name__=='__main__':unittest.main(verbosity=2)
