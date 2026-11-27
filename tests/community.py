"""Real opt-in community, private collection and temporary guest boundaries."""
import concurrent.futures,io,json,secrets,subprocess,unittest,urllib.parse
from PIL import Image
from integration import Client,initialize,BASE,ROOT
class Community(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use the isolated test deployment.')
  cls.admin,_=initialize();cls.original=cls.admin.request('/api/v1/admin/policy')[1]['policy']
 @classmethod
 def tearDownClass(cls):cls.admin.request('/api/v1/admin/policy','PATCH',cls.original)
 def setUp(self):
  self.accounts=[];self.member,self.owner=self.account();self.friend,self.friendid=self.account();self.anon=Client();self.policy={**self.original,'comments':True,'explore':True,'upload_requests':True,'guest_uploads':False};self.setpolicy()
  self.reset_guest_rates()
 def tearDown(self):
  self.admin.request('/api/v1/admin/policy','PATCH',self.original)
  for client,creds in self.accounts:
   self.call('/api/v1/auth/login','POST',creds,client=client)
   self.call('/api/v1/account','DELETE',{'confirmation':creds['email'],'password':creds['password']},client=client)
 def account(self):
  creds={'name':'Community '+secrets.token_hex(3),'email':'community-'+secrets.token_hex(7)+'@example.test','password':secrets.token_urlsafe(30),'role':'user'};r=self.call('/api/v1/admin/users','POST',creds,client=self.admin);client=Client();self.call('/api/v1/auth/login','POST',creds,client=client);self.accounts.append((client,creds));return client,r['id']
 def call(self,path,method='GET',data=None,status=200,client=None,headers=None,raw=False):
  s,r,_=(client or self.member).request(path,method,data,headers,raw=raw);self.assertEqual(s,status,r);return r
 def setpolicy(self,**patch):self.policy.update(patch);self.call('/api/v1/admin/policy','PATCH',self.policy,client=self.admin)
 def sql(self,query):
  return subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-At','-c',query],cwd=ROOT,check=True,capture_output=True,text=True).stdout.strip()
 def reset_guest_rates(self):
  subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','redis','sh','-c',"redis-cli --scan --pattern 'public-guest*' | while read -r key; do redis-cli DEL \"$key\" >/dev/null; done"],cwd=ROOT,check=True,capture_output=True)
 def upload(self,visibility='private'):
  s,r,_=self.member.upload(visibility=visibility);self.assertEqual(s,200,r);return r
 def incoming(self,path,key=None,data=None,client=None,origin=None):
  if data is None:
   b=io.BytesIO();Image.new('RGB',(100,80),(23,110,89)).save(b,'PNG');data=b.getvalue()
  boundary='public-'+secrets.token_hex(20);body=(f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="collected.png"\r\nContent-Type: image/png\r\n\r\n'.encode()+data+f'\r\n--{boundary}--\r\n'.encode());h={'Content-Type':'multipart/form-data; boundary='+boundary}
  if key:h['X-Luma-Request-Key']=key
  if origin:h['Origin']=origin
  return (client or self.anon).request(path,'POST',body,h)
 def request_link(self,**patch):
  r=self.call('/api/v1/requests','POST',{'title':'Private collection','description':'Send a screenshot','expires_hours':24,'max_files':10,'max_file_bytes':1048576,'max_total_bytes':10485760,**patch});key=urllib.parse.parse_qs(urllib.parse.urlsplit(r['url']).fragment)['key'][0];return r['id'],key
 def test_01_comments_require_both_opt_ins_and_image_access(self):
  im=self.upload();path='/api/v1/public/'+im['id']+'/comments';self.assertFalse(self.call(path)['enabled']);self.call('/api/v1/images/'+im['id'],'PATCH',{'comments_enabled':True});self.call(path,client=self.anon,status=404)
  share=self.call('/api/v1/shares','POST',{'image_id':im['id']});token=urllib.parse.parse_qs(urllib.parse.urlsplit(share['url']).query)['share'][0];url=path+'?share='+token
  self.assertTrue(self.call(url,client=self.anon)['enabled']);self.call(url,'POST',{'body':'No anonymous posting'},client=self.anon,status=401);self.call(path,'POST',{'body':'No access'},client=self.friend,status=404)
  literal='<img src=x onerror=alert(1)> stays plain text';comment=self.call(url,'POST',{'body':literal},client=self.friend);rows=self.call(url,client=self.anon)['comments'];self.assertEqual(rows[0]['body'],literal);self.assertNotIn('email',json.dumps(rows));self.assertNotIn('author_id',json.dumps(rows))
  self.call('/api/v1/shares/'+share['id'],'DELETE');self.call(url,client=self.friend,status=404);self.setpolicy(comments=False);self.assertEqual(self.call(path)['comments'],[]);self.call(path,'POST',{'body':'Off'},status=404)
 def test_02_comment_removal_author_owner_and_moderator(self):
  im=self.upload('unlisted');self.call('/api/v1/images/'+im['id'],'PATCH',{'comments_enabled':True});path='/api/v1/public/'+im['id']+'/comments';comment=self.call(path,'POST',{'body':'A signed-in comment'},client=self.friend);url=path+'/'+comment['id']
  self.call(url,'DELETE',{},status=400);self.call(url,'DELETE',{'reason':'Owner discussion cleanup'});self.assertEqual(self.call(path)['comments'],[])
  own=self.call(path,'POST',{'body':'Author removes their own'},client=self.friend);self.call(path+'/'+own['id'],'DELETE',{},client=self.friend)
  another=self.call(path,'POST',{'body':'A moderator review'},client=self.friend);self.call(path+'/'+another['id'],'DELETE',{'reason':'Moderator review complete'},client=self.admin);self.assertEqual(self.call(path)['comments'],[])
  self.assertGreater(int(self.sql("SELECT count(*) FROM audit_events WHERE detail LIKE 'Removed comment %' AND image_id='"+im['id']+"'")),0)
 def test_03_explore_is_explicit_and_follows_privacy_moderation(self):
  im=self.upload('public');ids=lambda:[i['id']for i in self.call('/api/v1/public/explore',client=self.anon)['images']];self.assertNotIn(im['id'],ids());self.call('/api/v1/images/'+im['id'],'PATCH',{'explore':True});self.assertIn(im['id'],ids());self.call('/api/v1/images/'+im['id'],'PATCH',{'visibility':'private'});self.assertNotIn(im['id'],ids());self.call('/api/v1/images/'+im['id'],'PATCH',{'explore':True},status=400)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'visibility':'public'});self.assertNotIn(im['id'],ids());self.call('/api/v1/images/'+im['id'],'PATCH',{'explore':True});self.call('/api/v1/admin/images/'+im['id'],'PATCH',{'blocked':True,'reason':'Explore moderation fixture'},client=self.admin);self.assertNotIn(im['id'],ids());self.setpolicy(explore=False);self.call('/api/v1/public/explore',client=self.anon,status=404)
 def test_04_collection_key_scope_private_defaults_export_and_revocation(self):
  folder=self.call('/api/v1/folders','POST',{'name':'Incoming collection','defaults':{'visibility':'public','retain_metadata':True}});rid,key=self.request_link(folder_id=folder['id']);path='/api/v1/public/requests/'+rid
  self.call(path,client=self.anon,status=404);self.call(path,client=self.anon,headers={'X-Luma-Request-Key':'wrong'},status=404);self.call('/api/v1/requests/'+rid+'/link',client=self.friend,status=404)
  self.assertEqual(self.call(path,client=self.anon,headers={'X-Luma-Request-Key':key})['received_files'],0);s,r,_=self.incoming(path,key);self.assertEqual(s,200,r);self.assertNotIn('id',r);self.assertNotIn('url',r)
  images=self.call('/api/v1/images?source=request')['images'];self.assertEqual(len(images),1);self.assertEqual(images[0]['visibility'],'private');self.assertEqual(images[0]['folder_id'],folder['id']);self.call('/i/'+images[0]['id']+'.png',client=self.anon,status=404);self.assertEqual(self.call(path,client=self.anon,headers={'X-Luma-Request-Key':key})['received_files'],1)
  export=self.call('/api/v1/account/export');self.assertNotIn(key,json.dumps(export));self.assertNotIn('key_cipher',json.dumps(export));self.assertEqual(export['records']['upload_requests'][0]['id'],rid)
  self.call('/api/v1/requests/'+rid,'DELETE');self.call(path,client=self.anon,headers={'X-Luma-Request-Key':key},status=404);self.assertEqual(self.incoming(path,key)[0],404);self.assertEqual(self.call('/api/v1/images?source=request')['total'],1)
 def test_05_collection_atomic_limits_failures_expiry_and_disable(self):
  rid,key=self.request_link(max_files=1);path='/api/v1/public/requests/'+rid
  self.assertEqual(self.incoming(path,key,data=b'not an image')[0],415)
  with concurrent.futures.ThreadPoolExecutor(max_workers=2)as pool:results=list(pool.map(lambda _:self.incoming(path,key,client=Client())[0],range(2)))
  self.assertEqual(sorted(results),[200,413]);self.assertEqual(self.call('/api/v1/requests')[0]['received_files'],1)
  rid,key=self.request_link();path='/api/v1/public/requests/'+rid;self.assertEqual(self.incoming(path,key,data=b'x'*1048577)[0],413);self.assertEqual(self.incoming(path,key,origin='https://wrong.test')[0],403)
  self.sql(f"UPDATE upload_requests SET expires_at=now()-interval '1 minute' WHERE id='{rid}'");self.assertEqual(self.incoming(path,key)[0],404)
  rid,key=self.request_link();self.setpolicy(upload_requests=False);self.assertEqual(self.incoming('/api/v1/public/requests/'+rid,key)[0],404)
 def test_06_guest_defaults_deletion_limits_and_owner_state(self):
  self.call('/api/v1/public/guest',client=self.anon,status=404);self.setpolicy(guest_uploads=True,guest_owner=self.owner,guest_max_bytes=1048576,guest_daily_limit=1);info=self.call('/api/v1/public/guest',client=self.anon);self.assertEqual(info['expires_hours'],24)
  s,r,_=self.incoming('/api/v1/public/guest');self.assertEqual(s,200,r);self.assertIn('delete_key',r);im=self.call('/api/v1/images/'+r['id']);self.assertEqual(im['visibility'],'unlisted');self.assertEqual(im['source'],'guest');self.assertIsNotNone(im['expires_at']);self.assertFalse(im['explore']);self.assertFalse(im['comments_enabled']);self.call('/i/'+r['id']+'.png',client=self.anon,raw=True)
  self.assertEqual(self.incoming('/api/v1/public/guest')[0],429);self.call('/api/v1/public/guest/'+r['id'],'DELETE',client=self.anon,headers={'X-Luma-Delete-Key':'wrong'},status=404);self.call('/api/v1/public/guest/'+r['id'],'DELETE',client=self.anon,headers={'X-Luma-Delete-Key':r['delete_key']});self.call('/i/'+r['id']+'.png',client=self.anon,status=404)
  self.setpolicy(guest_daily_limit=100);self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'disabled':True},client=self.admin);self.assertEqual(self.incoming('/api/v1/public/guest')[0],404);self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'disabled':False},client=self.admin)
 def test_07_guest_rate_policy_limit_and_scoped_request_tokens(self):
  self.setpolicy(guest_uploads=True,guest_owner=self.owner,guest_max_bytes=1000,guest_daily_limit=100)
  self.assertEqual(self.incoming('/api/v1/public/guest',data=b'x'*1001)[0],413)
  self.assertEqual(self.incoming('/api/v1/public/guest',data=b'bad')[0],415);self.assertEqual(self.incoming('/api/v1/public/guest',data=b'bad')[0],415);self.assertEqual(self.incoming('/api/v1/public/guest',data=b'bad')[0],429)
  creds=self.accounts[0][1];token=self.call('/api/v1/account/tokens','POST',{'name':'Request reader','scopes':['requests:read'],'expires_days':1,'rate_limit':100,'password':creds['password']})['token'];headers={'Authorization':'Bearer '+token,'Origin':None};self.call('/api/v1/requests',client=self.anon,headers=headers);self.call('/api/v1/requests','POST',{},client=self.anon,headers=headers,status=403)
 def test_08_collection_revoke_waits_for_admitted_transaction(self):
  rid,key=self.request_link();cmd=['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-At','-v','ON_ERROR_STOP=1'];process=subprocess.Popen(cmd,cwd=ROOT,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  process.stdin.write(f"BEGIN;\nSELECT id FROM users WHERE id='{self.owner}' FOR UPDATE;\nSELECT pg_sleep(1);\nUPDATE upload_requests SET received_files=received_files+1 WHERE id='{rid}';\nCOMMIT;\n");process.stdin.close()
  try:
   self.assertEqual(process.stdout.readline().strip(),'BEGIN');self.assertEqual(process.stdout.readline().strip(),self.owner);self.call('/api/v1/requests/'+rid,'DELETE');process.wait(timeout=10);self.assertEqual(process.returncode,0,process.stderr.read());self.assertIsNotNone(self.call('/api/v1/requests')[0]['revoked_at'])
  finally:
   process.wait(timeout=10);process.stdout.close();process.stderr.close()
if __name__=='__main__':unittest.main(verbosity=2)
