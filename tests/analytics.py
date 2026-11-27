"""Request accounting, privacy, report scopes and actual worker storage samples."""
import json,secrets,subprocess,time,unittest,urllib.parse
from integration import Client,initialize,BASE,ROOT
UA='Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/130.0.0.0 Safari/537.36'
class Analytics(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use isolated deployment.')
  cls.admin,_=initialize();cls.policy=cls.admin.request('/api/v1/admin/policy')[1]['policy'];cls.creds={'name':'Analytics fixture','email':f'analytics-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'};s,r,_=cls.admin.request('/api/v1/admin/users','POST',cls.creds);assert s==200,r;cls.owner=r['id'];cls.client=Client();assert cls.client.request('/api/v1/auth/login','POST',cls.creds)[0]==200
 @classmethod
 def tearDownClass(cls):
  cls.admin.request('/api/v1/admin/policy','PATCH',cls.policy);assert cls.client.request('/api/v1/account','DELETE',{'confirmation':cls.creds['email'],'password':cls.creds['password']})[0]==200
 def call(self,path,method='GET',data=None,status=200,client=None,headers=None):
  s,r,_=(client or self.client).request(path,method,data,headers);self.assertEqual(s,status,r);return r
 def sql(self,query):
  result=subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-At','-c',query],cwd=ROOT,check=True,capture_output=True,text=True);return result.stdout.strip()
 def image(self,folder=None):
  s,r,_=self.client.upload(folder=folder,visibility='unlisted');self.assertEqual(s,200,r);return r
 def report(self,**params):return self.call('/api/v1/analytics?'+urllib.parse.urlencode(params))
 def poll(self,predicate,**params):
  for _ in range(40):
   report=self.report(**params)
   if predicate(report):return report
   time.sleep(.15)
  self.fail('Analytics did not record the expected data')
 def get(self,image,query='',agent=UA,method='GET',extra=None):
  return Client().request('/i/'+image['id']+'.png'+query,method,headers={'User-Agent':agent,'Referer':'https://referrer.example.test/private/path?secret=never-store-this',**(extra or{})},raw=True)
 def test_01_real_requests_visits_bots_cache_bytes_and_private_referrers(self):
  im=self.image();s,original,h=self.get(im);self.assertEqual(s,200);s,b,_=self.get(im,extra={'If-None-Match':h['ETag']});self.assertEqual(s,304);self.assertFalse(b)
  s,one,_=self.get(im,'?w=31&blur=0.1');self.assertEqual(s,200);s,two,_=self.get(im,'?w=31&blur=0.1');self.assertEqual(s,200);self.assertEqual(one,two)
  s,download,_=self.get(im,'?download=true');self.assertEqual(s,200)
  s,head,_=self.get(im,method='HEAD');self.assertEqual(s,200);self.assertFalse(head)
  s,bot,_=self.get(im,agent='curl/8.0');self.assertEqual(s,200)
  for _ in range(2):self.assertEqual(Client().request('/api/v1/public/'+im['id']+'/visit','POST',headers={'User-Agent':UA},raw=True)[0],204)
  report=self.poll(lambda r:r['current']['requests']==7 and r['current']['viewer_visits']==2,image=im['id']);m=report['current'];self.assertEqual(m['downloads'],1);self.assertEqual(m['unique_viewer_days'],1);self.assertEqual(m['automated_requests'],1);self.assertEqual(m['cache_hits'],1);self.assertEqual(m['cache_misses'],1);self.assertEqual(m['conditional_requests'],1);self.assertEqual(m['bandwidth'],len(original)+len(one)+len(two)+len(download)+len(bot))
  clean=self.report(image=im['id'],exclude_bots='true');self.assertEqual(clean['current']['requests'],6);self.assertEqual(clean['current']['automated_requests'],0)
  rows=json.loads(self.sql(f"SELECT json_agg(json_build_object('referrer',referrer,'visitor',visitor,'browser',browser,'os',os,'device',device)) FROM delivery_events WHERE image_id='{im['id']}'"));self.assertTrue(all(r['referrer']in['','referrer.example.test']for r in rows));self.assertTrue(all(len(r['visitor'])==32 for r in rows));self.assertNotIn('never-store-this',json.dumps(rows));self.assertTrue(any(r['browser']=='Chrome'and r['os']=='Windows'for r in rows))
  self.assertEqual(report['most_viewed'][0]['id'],im['id']);self.assertEqual(report['downloads'][0]['image_id'],im['id']);self.assertEqual(report['distributions']['countries'][0]['name'],'ZZ')
 def test_02_scopes_global_permission_and_personal_token(self):
  im=self.image();self.get(im);self.poll(lambda r:r['current']['requests']==1,image=im['id'])
  self.call('/api/v1/analytics?global=true',status=403);self.call('/api/v1/analytics?owner='+str(__import__('uuid').uuid4()),status=403);self.call('/api/v1/analytics',client=Client(),status=401)
  own=self.call('/api/v1/analytics?global=true&owner='+self.owner,client=self.admin);self.assertEqual(own['scope']['owner'],self.owner)
  other=self.call('/api/v1/analytics?image='+im['id'],client=self.admin,status=404)
  token=self.call('/api/v1/account/tokens','POST',{'name':'Analytics scope','scopes':['stats:read'],'expires_days':1,'rate_limit':30,'password':self.creds['password']})['token'];self.call('/api/v1/analytics?image='+im['id'],client=Client(),headers={'Authorization':'Bearer '+token,'Origin':None})
  for query in ['days=0','days=999','days=30&bucket=hour','bucket=drop','country=USA']:
   self.call('/api/v1/analytics?'+query,status=400)
 def test_03_previous_period_and_empty_bucket_values(self):
  im=self.image();self.get(im);self.poll(lambda r:r['current']['requests']==1,image=im['id']);self.sql(f"UPDATE delivery_events SET created_at=now()-interval '10 days' WHERE image_id='{im['id']}'")
  report=self.report(image=im['id'],days=7,bucket='day');self.assertEqual(report['current']['requests'],0);self.assertEqual(report['previous']['requests'],1);self.assertTrue(all(row['requests']==0 for row in report['history']));self.assertIn(len(report['history']),[7,8]);self.assertEqual(self.report(image=im['id'],days=1,bucket='hour')['period']['bucket'],'hour')
 def test_04_collection_switch_and_referrer_preference(self):
  im=self.image();self.call('/api/v1/admin/policy','PATCH',{**self.policy,'analytics':False},client=self.admin)
  try:
   self.get(im);time.sleep(.25);self.assertFalse(self.report(image=im['id'])['collection']['enabled']);self.assertEqual(self.report(image=im['id'])['current']['requests'],0)
   self.call('/api/v1/admin/policy','PATCH',{**self.policy,'analytics':True,'analytics_referrers':False},client=self.admin);self.get(im);self.poll(lambda r:r['current']['requests']==1,image=im['id']);self.assertEqual(self.sql(f"SELECT referrer FROM delivery_events WHERE image_id='{im['id']}'"),'')
  finally:self.call('/api/v1/admin/policy','PATCH',self.policy,client=self.admin)
 def test_05_folder_membership_at_delivery_time(self):
  parent=self.call('/api/v1/folders','POST',{'name':'Analytics parent'})['id'];child=self.call('/api/v1/folders','POST',{'name':'Analytics child','parent_id':parent})['id'];im=self.image(child);self.get(im);self.poll(lambda r:r['current']['requests']==1,image=im['id']);self.assertEqual(self.report(folder=parent)['current']['requests'],1)
  self.call('/api/v1/images/'+im['id'],'PATCH',{'clear_folder':True});self.get(im);self.poll(lambda r:r['current']['requests']==2,image=im['id']);self.assertEqual(self.report(folder=parent)['current']['requests'],1);self.assertEqual(self.report(folder=parent)['inventory']['images'],0)
 def test_06_actual_daily_storage_sample(self):
  expected=self.call('/api/v1/stats')['summary']['storage'];deadline=time.monotonic()+95
  while time.monotonic()<deadline:
   report=self.report()
   if report['storage_history']and report['storage_history'][-1]['bytes']==expected:break
   time.sleep(2)
  else:self.fail('Worker did not record a matching daily storage sample')
  self.assertEqual(report['storage_history'][-1]['bytes'],report['inventory']['storage'])
 def test_07_local_country_lookup_and_country_filter(self):
  im=self.image();self.call('/api/v1/admin/policy','PATCH',{**self.policy,'analytics_geo':True},client=self.admin)
  try:
   self.get(im,extra={'X-Forwarded-For':'2.125.160.216'});report=self.poll(lambda r:r['current']['requests']==1,image=im['id']);self.assertTrue(report['collection']['geography']);self.assertEqual(report['distributions']['countries'][0]['name'],'GB');self.assertEqual(self.report(image=im['id'],country='GB')['current']['requests'],1);self.assertEqual(self.report(image=im['id'],country='US')['current']['requests'],0)
  finally:self.call('/api/v1/admin/policy','PATCH',self.policy,client=self.admin)
 def test_08_account_export_includes_owned_history_without_visitor_hashes(self):
  export=self.call('/api/v1/account/export');self.assertIn('storage_history',export['records']);self.assertTrue(export['records']['delivery_analytics']);self.assertTrue(all('visitor'not in row for row in export['records']['delivery_analytics']));self.assertIn('account_profile',export['records']);self.assertNotIn('token_hash',json.dumps(export));self.assertNotIn('password_hash',json.dumps(export))
if __name__=='__main__':unittest.main(verbosity=2)
