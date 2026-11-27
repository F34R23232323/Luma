"""Administration, moderation, limits and durable audit checks on the isolated stack."""
import concurrent.futures,io,json,secrets,subprocess,unittest,urllib.parse,zipfile
from integration import Client,initialize,BASE,ROOT
class Operations(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use isolated test stack.')
  cls.admin,_=initialize();cls.policy=cls.admin.request('/api/v1/admin/policy')[1]['policy'];cls.people=[]
  for role in ['user','moderator']:
   creds={'name':'Operations '+role,'email':f'operations-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':role};s,r,_=cls.admin.request('/api/v1/admin/users','POST',creds);assert s==200,r;c=Client();assert c.request('/api/v1/auth/login','POST',creds)[0]==200;cls.people.append((c,creds,r['id']))
  cls.member,cls.creds,cls.owner=cls.people[0];cls.moderator,_,_=cls.people[1]
 @classmethod
 def tearDownClass(cls):
  cls.admin.request('/api/v1/admin/policy','PATCH',cls.policy)
  for c,creds,id in cls.people:assert c.request('/api/v1/account','DELETE',{'confirmation':creds['email'],'password':creds['password']})[0]==200
 def call(self,path,method='GET',data=None,status=200,client=None,headers=None):
  s,r,_=(client or self.admin).request(path,method,data,headers);self.assertEqual(s,status,r);return r
 def sql(self,query):
  r=subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-At','-c',query],cwd=ROOT,check=True,capture_output=True,text=True);return r.stdout.strip()
 def image(self,visibility='unlisted',folder=None):
  s,r,_=self.member.upload(visibility=visibility,folder=folder);self.assertEqual(s,200,r);return r
 def test_01_permissions_and_token_metadata(self):
  for path in ['images','reports','system','jobs','logs','tokens']:
   self.call('/api/v1/admin/'+path,status=403,client=self.member)
  self.call('/api/v1/admin/images',client=self.moderator);self.call('/api/v1/admin/reports',client=self.moderator)
  for path in ['system','jobs','logs','tokens']:self.call('/api/v1/admin/'+path,status=403,client=self.moderator)
  token=self.call('/api/v1/account/tokens','POST',{'name':'Oversight fixture','scopes':['images:read'],'password':self.creds['password'],'rate_limit':30,'expires_days':1},client=self.member)
  rows=self.call('/api/v1/admin/tokens?owner='+self.owner);row=next(t for t in rows if t['name']=='Oversight fixture');self.assertNotIn('token_hash',str(rows));self.assertNotIn(token['token'],str(rows));self.call('/api/v1/admin/tokens',client=Client(),headers={'Authorization':'Bearer '+token['token']},status=403)
  self.call('/api/v1/admin/tokens/'+row['id'],'DELETE');self.call('/api/v1/images',client=Client(),headers={'Authorization':'Bearer '+token['token']},status=401)
 def test_02_reports_block_every_delivery_path_and_owner_cannot_restore(self):
  folder=self.call('/api/v1/folders','POST',{'name':'Moderation '+secrets.token_hex(3)},client=self.member);im=self.image(folder=folder['id']);id=im['id'];path='/i/'+id+'.png'
  share=self.call('/api/v1/shares','POST',{'image_id':id},client=self.member);cap=urllib.parse.urlparse(share['url']).query
  album=self.call('/api/v1/albums','POST',{'folder_id':folder['id'],'title':'Moderation album'},client=self.member)
  s,b,h=Client().request(path,raw=True);self.assertEqual(s,200)
  self.call('/api/v1/images/'+id+'/report','POST',{'reason':'Please review this test image'},client=self.moderator)
  duplicate=self.call('/api/v1/images/'+id+'/report','POST',{'reason':'Duplicate report explanation'},client=self.moderator);self.assertFalse(duplicate['created'])
  report=next(r for r in self.call('/api/v1/admin/reports')if r['image_id']==id)
  self.call('/api/v1/admin/reports/'+report['id'],'PATCH',{'action':'removed','reason':'Test moderation takedown'},client=self.moderator)
  for p in [path,path+'?w=17','/t/'+id+'.webp','/r/'+id,path+'?'+cap,path+'?album='+album['alias'],'/api/v1/public/'+id]:
   self.assertEqual(Client().request(p,headers={'If-None-Match':h['ETag']},raw=True)[0],404,p)
  self.assertEqual(self.member.request('/api/v1/images/'+id+'/preview',raw=True)[0],404)
  self.call('/api/v1/images/'+id,'PATCH',{'restore':True,'visibility':'public'},client=self.member);self.assertEqual(self.member.request(path,raw=True)[0],404)
  public=self.call('/api/v1/public/albums/'+album['alias'],client=Client());self.assertNotIn(id,[x['id']for x in public['images']])
  s,z,_=self.member.request('/api/v1/folders/'+folder['id']+'/archive',raw=True);self.assertEqual(s,200);self.assertNotIn(id,str(zipfile.ZipFile(io.BytesIO(z)).namelist()))
  self.call('/api/v1/admin/images/'+id,'PATCH',{'blocked':False,'reason':'Review completed; release fixture'},client=self.moderator);self.assertEqual(Client().request(path,raw=True)[0],200)
 def test_03_private_inspection_and_report_privacy(self):
  im=self.image('private');id=im['id'];self.call('/api/v1/images/'+id+'/report','POST',{'reason':'Cannot report inaccessible private image'},client=self.moderator,status=404)
  self.assertEqual(self.member.request('/api/v1/admin/images/'+id+'/preview',raw=True)[0],403)
  s,b,h=self.moderator.request('/api/v1/admin/images/'+id+'/preview',raw=True);self.assertEqual(s,200);self.assertEqual(h['Cache-Control'],'private, no-store');self.assertTrue(b.startswith(b'RIFF'))
  logs=self.call('/api/v1/admin/logs?q=Inspected');self.assertTrue(any(r['image_id']==id for r in logs['audit']))
  self.call('/api/v1/admin/images/'+id,'PATCH',{'blocked':True,'reason':'bad'},client=self.moderator,status=400)
 def test_04_bandwidth_is_atomic_and_independent_of_analytics(self):
  im=self.image();id=im['id'];path='/i/'+id+'.png';s,b,h=Client().request(path,raw=True);self.assertEqual(s,200)
  used=int(self.sql(f"SELECT COALESCE(sum(bandwidth),0) FROM account_usage WHERE owner_id='{self.owner}' AND day>=date_trunc('month',current_date)::date"))
  try:
   self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'bandwidth_limit':used+len(b)})
   self.call('/api/v1/admin/policy','PATCH',{**self.policy,'analytics':False})
   with concurrent.futures.ThreadPoolExecutor(max_workers=5)as pool:statuses=list(pool.map(lambda _:Client().request(path,raw=True)[0],range(5)))
   self.assertEqual(statuses.count(200),1,statuses);self.assertEqual(statuses.count(429),4,statuses)
   self.assertEqual(Client().request(path,'HEAD',raw=True)[0],200)
   self.assertEqual(Client().request(path,headers={'If-None-Match':h['ETag']},raw=True)[0],304)
   self.assertEqual(self.member.request('/api/v1/images/'+id+'/preview',raw=True)[0],429)
   self.assertEqual(self.member.request('/api/v1/images/'+id+'/preview','HEAD',raw=True)[0],200)
   self.assertEqual(self.member.request('/api/v1/account/archive',raw=True)[0],429)
  finally:self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'bandwidth_limit':0});self.call('/api/v1/admin/policy','PATCH',self.policy)
 def test_05_daily_upload_limits_and_operator_ceiling(self):
  used=int(self.sql(f"SELECT COALESCE(sum(uploads),0) FROM account_usage WHERE owner_id='{self.owner}' AND day=current_date"))
  try:
   self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'daily_upload_limit':used+1});self.image();self.assertEqual(self.member.upload()[0],429)
   self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'daily_upload_limit':0});self.call('/api/v1/admin/policy','PATCH',{**self.policy,'max_upload_bytes':10});self.assertEqual(self.member.upload()[0],413)
   self.call('/api/v1/admin/policy','PATCH',{**self.policy,'max_upload_bytes':10**12},status=400)
  finally:self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'daily_upload_limit':0});self.call('/api/v1/admin/policy','PATCH',self.policy)
 def test_06_maintenance_administrator_recovery_and_notices(self):
  im=self.image()
  try:
   self.call('/api/v1/admin/policy','PATCH',{**self.policy,'maintenance':True,'announcements':['Scheduled maintenance fixture']})
   self.call('/api/v1/images',client=self.member,status=503);self.assertEqual(Client().request('/i/'+im['id']+'.png',raw=True)[0],503)
   self.call('/api/v1/images');self.call('/api/v1/admin/policy');self.call('/api/v1/health',client=Client())
   status=self.call('/api/v1/auth/status',client=Client());self.assertTrue(status['maintenance']);self.assertEqual(status['announcements'],['Scheduled maintenance fixture'])
  finally:self.call('/api/v1/admin/policy','PATCH',self.policy)
 def test_07_cache_health_workers_and_job_control(self):
  im=self.image();id=im['id'];s,original,_=Client().request('/i/'+id+'.png',raw=True);self.assertEqual(s,200);self.assertEqual(Client().request('/i/'+id+'.gif',raw=True)[0],200)
  health=self.call('/api/v1/admin/system');self.assertTrue(health['database']and health['redis']and health['storage']);self.assertGreater(health['cache_files'],0)
  result=self.call('/api/v1/admin/cache','DELETE');self.assertGreater(result['files'],0);self.assertEqual(Client().request('/i/'+id+'.png',raw=True)[1],original);self.assertEqual(Client().request('/i/'+id+'.gif',raw=True)[0],200)
  job=self.sql(f"INSERT INTO jobs(image_id,kind,available_at) VALUES('{id}','thumbnail',now()+interval '1 day') RETURNING id").splitlines()[0]
  self.call('/api/v1/admin/jobs/'+job,'POST',{'action':'cancel'});self.assertEqual(self.sql('SELECT status FROM jobs WHERE id='+job),'cancelled');self.call('/api/v1/admin/jobs/'+job,'POST',{'action':'retry'})
  jobs=self.call('/api/v1/admin/jobs');self.assertTrue(any(w['healthy']for w in jobs['workers']));logs=self.call('/api/v1/admin/logs');self.assertTrue(logs['application']);self.assertTrue(any('processing job '+job in e['detail']for e in logs['audit']))
 def test_08_configured_api_rate_limit_and_recovery(self):
  self.call('/api/v1/images',client=self.member)
  try:
   self.call('/api/v1/admin/policy','PATCH',{**self.policy,'api_requests_per_minute':1})
   self.call('/api/v1/images',client=self.member,status=429)
   self.call('/api/v1/auth/me',client=self.member)
   self.call('/api/v1/admin/policy','PATCH',{**self.policy,'api_requests_per_minute':0})
   self.call('/api/v1/images',client=self.member)
  finally:self.call('/api/v1/admin/policy','PATCH',self.policy)
 def test_09_audit_survives_actor_account_deletion(self):
  im=self.image();self.call('/api/v1/admin/images/'+im['id'],'PATCH',{'blocked':True,'reason':'Audit retention fixture'},client=self.moderator)
  c,creds,id=self.people[-1];self.call('/api/v1/account','DELETE',{'confirmation':creds['email'],'password':creds['password']},client=c);self.people.pop()
  logs=self.call('/api/v1/admin/logs?q=Audit%20retention%20fixture');self.assertTrue(any(e['actor_id']==id for e in logs['audit']))
 def test_10_bandwidth_failure_does_not_consume_a_share_view(self):
  im=self.image();s,body,_=Client().request('/i/'+im['id']+'.png',raw=True);self.assertEqual(s,200)
  share=self.call('/api/v1/shares','POST',{'image_id':im['id'],'max_views':1},client=self.member);url=urllib.parse.urlparse(share['url']);path=url.path+'?'+url.query
  used=int(self.sql(f"SELECT COALESCE(sum(bandwidth),0) FROM account_usage WHERE owner_id='{self.owner}' AND day>=date_trunc('month',current_date)::date"))
  try:
   self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'bandwidth_limit':used+len(body)-1});self.assertEqual(Client().request(path,raw=True)[0],429)
   self.assertEqual(self.sql(f"SELECT views FROM shares WHERE id='{share['id']}'"),'0')
  finally:self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'bandwidth_limit':0})
  self.assertEqual(Client().request(path,raw=True)[0],200);self.assertEqual(self.sql(f"SELECT views FROM shares WHERE id='{share['id']}'"),'1')
if __name__=='__main__':unittest.main(verbosity=2)
