"""Real outbound jobs/signatures on an isolated public-IP Docker test network."""
import hashlib,hmac,io,json,os,secrets,subprocess,time,unittest,urllib.parse
from PIL import Image
from integration import Client,initialize,BASE,ROOT
class Webhooks(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  if BASE!='http://localhost:18080':raise RuntimeError('Use isolated test stack.')
  cls.admin,_=initialize()
 def setUp(self):
  self.creds={'name':'Webhook fixture','email':f'hooks-{secrets.token_hex(6)}@example.test','password':secrets.token_urlsafe(30),'role':'user'};self.owner=self.call('/api/v1/admin/users','POST',self.creds,client=self.admin)['id'];self.member=Client();self.call('/api/v1/auth/login','POST',self.creds);self.path='/receive/'+secrets.token_hex(8)
 def tearDown(self):self.call('/api/v1/account','DELETE',{'confirmation':self.creds['email'],'password':self.creds['password']})
 def call(self,path,method='GET',data=None,status=200,client=None):
  s,r,_=(client or self.member).request(path,method,data);self.assertEqual(s,status,r);return r
 def sql(self,query):
  r=subprocess.run(['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-At','-c',query],cwd=ROOT,check=True,capture_output=True,text=True);return r.stdout.strip()
 def hook(self,**kwargs):return self.call('/api/v1/webhooks','POST',{'name':'Receiver fixture','url':'http://receiver.public.test'+self.path,'kind':'generic','events':['upload'],**kwargs})
 def records(self):return [r for r in self.call('http://localhost:18055/control/events',client=Client())if r['path']==self.path]
 def configure(self,statuses):self.call('http://localhost:18055/control/config','POST',{'path':self.path,'statuses':statuses},client=Client())
 def poll(self,predicate,timeout=20):
  until=time.monotonic()+timeout
  while time.monotonic()<until:
   value=predicate()
   if value:return value
   time.sleep(.25)
  self.fail('Expected durable webhook state was not reached')
 def deliveries(self,id):return self.call('/api/v1/webhooks/'+id+'/deliveries')
 def status(self,id,status):return self.poll(lambda:next((d for d in self.deliveries(id)if d['status']==status),None))
 def upload(self,token=None,data=None):
  s,r,_=self.member.upload(token=token,data=data);self.assertEqual(s,200,r);return r
 def signature(self,event,secret):
  expected='sha256='+hmac.new(secret.encode(),(event['headers']['timestamp']+'.'+event['body']).encode(),hashlib.sha256).hexdigest();self.assertTrue(hmac.compare_digest(expected,event['headers']['signature']));self.assertLess(abs(time.time()-int(event['headers']['timestamp'])),30)
 def test_01_private_destinations_credentials_and_permissions(self):
  for url in ['https://127.0.0.1/hook','http://169.254.169.254/metadata','https://10.0.0.2/hook','https://user:pass@example.com/hook','https://example.com/hook#fragment']:
   self.call('/api/v1/webhooks','POST',{'name':'Blocked','url':url,'kind':'generic','events':['upload']},status=400)
  self.call('/api/v1/webhooks',client=Client(),status=401);hook=self.hook();self.call('/api/v1/webhooks/'+hook['id']+'/deliveries',client=self.admin,status=404)
  listing=self.call('/api/v1/webhooks');self.assertNotIn(hook['secret'],json.dumps(listing));self.assertNotIn('url_cipher',str(listing));self.assertNotIn(self.path,str(listing))
  ciphertext=self.sql(f"SELECT url_cipher FROM webhooks WHERE id='{hook['id']}'");self.assertNotIn('http://receiver.public.test',ciphertext)
 def test_02_actual_upload_signature_and_current_secret(self):
  hook=self.hook();im=self.upload();delivery=self.status(hook['id'],'done');event=self.records()[0];self.signature(event,hook['secret']);payload=json.loads(event['body']);self.assertEqual(payload['event'],'upload');self.assertEqual(payload['image_id'],im['id']);self.assertEqual(event['headers']['delivery'],delivery['id']);self.assertNotIn('token',event['body']);self.assertNotIn('http',event['body'])
  secret=self.call('/api/v1/webhooks/'+hook['id']+'/rotate','POST')['secret'];self.call('/api/v1/webhooks/'+hook['id']+'/test','POST');event=self.poll(lambda:self.records()[1]if len(self.records())>=2 else None);self.signature(event,secret)
 def test_03_transient_retry_stable_id_and_redirect_rejection(self):
  self.configure([500,204]);hook=self.hook();queued=self.call('/api/v1/webhooks/'+hook['id']+'/test','POST');self.poll(lambda:next((d for d in self.deliveries(hook['id'])if d['attempts']==1 and d['status']=='pending'),None));self.sql(f"UPDATE webhook_deliveries SET available_at=now() WHERE id='{queued['id']}'");delivery=self.status(hook['id'],'done');self.assertEqual(delivery['attempts'],2);records=self.records();self.assertEqual(len(records),2);self.assertEqual(records[0]['headers']['delivery'],records[1]['headers']['delivery'])
  self.configure([302]);self.call('/api/v1/webhooks/'+hook['id']+'/test','POST');failed=self.status(hook['id'],'failed');self.assertEqual(failed['attempts'],1);self.assertEqual(failed['response_code'],302)
  self.configure([204]);self.call('/api/v1/webhooks/'+hook['id']+'/deliveries/'+failed['id']+'/retry','POST');self.poll(lambda:any(d['id']==failed['id']and d['status']=='done'for d in self.deliveries(hook['id'])))
 def test_04_disable_cancel_and_profile_filtering(self):
  profile=self.call('/api/v1/profiles','POST',{'name':'Webhook routed profile','visibility':'private','tags':[],'date_routing':'none'});hook=self.hook(profile_id=profile['id']);self.upload();self.assertEqual(self.deliveries(hook['id']),[]);im=self.upload(token=profile['token']);event=self.status(hook['id'],'done');self.assertEqual(event['payload']['image_id'],im['id'])
  self.call('/api/v1/webhooks/'+hook['id'],'PATCH',{'enabled':False});self.upload(token=profile['token']);self.assertEqual(len(self.deliveries(hook['id'])),1);self.call('/api/v1/webhooks/'+hook['id']+'/test','POST',status=404)
 def test_05_lifecycle_events_notifications_and_expiration(self):
  hook=self.hook(events=['upload','delete','share.created','share.expired','moderation']);self.call('/api/v1/settings','PATCH',{'notifications':{'upload':True,'share.expired':True}});im=self.upload();share=self.call('/api/v1/shares','POST',{'image_id':im['id'],'expires_hours':1});self.call('/api/v1/admin/images/'+im['id'],'PATCH',{'blocked':True,'reason':'Integration moderation fixture'},client=self.admin);self.call('/api/v1/images/'+im['id'],'DELETE')
  self.sql(f"UPDATE shares SET expires_at=now()-interval '1 minute' WHERE id='{share['id']}'")
  self.poll(lambda:{d['payload']['event']for d in self.deliveries(hook['id'])if d['status']=='done'}=={'upload','delete','share.created','share.expired','moderation'},timeout=95)
  notices=self.call('/api/v1/notifications');self.assertTrue(notices['unread']);self.assertTrue({'upload','moderation','share.expired'}<={n['kind']for n in notices['notifications']});one=notices['notifications'][0]['id'];self.call('/api/v1/notifications/'+str(one),'DELETE',client=self.admin);self.assertIn(one,[n['id']for n in self.call('/api/v1/notifications')['notifications']]);self.call('/api/v1/notifications','PATCH');self.assertEqual(self.call('/api/v1/notifications')['unread'],0);self.call('/api/v1/notifications/'+str(one),'DELETE');self.assertNotIn(one,[n['id']for n in self.call('/api/v1/notifications')['notifications']])
 def test_06_quota_warning_and_discord_mentions(self):
  hook=self.hook(events=['quota.warning']);self.call('/api/v1/admin/users/'+self.owner,'PATCH',{'quota':1300000},client=self.admin);output=io.BytesIO();Image.frombytes('RGB',(600,600),os.urandom(600*600*3)).save(output,'PNG');self.upload(data=output.getvalue());self.status(hook['id'],'done');self.assertEqual(json.loads(self.records()[0]['body'])['event'],'quota.warning')
  self.sql(f"UPDATE webhooks SET kind='discord' WHERE id='{hook['id']}'");self.call('/api/v1/webhooks/'+hook['id']+'/test','POST');event=self.poll(lambda:self.records()[1]if len(self.records())>1 else None);payload=json.loads(event['body']);self.assertEqual(payload['allowed_mentions'],{'parse':[]});self.assertIn('Luma',payload['content']);self.assertNotIn('embeds',payload)
 def test_07_queue_admission_and_export_omit_credentials(self):
  hook=self.hook();hid=hook['id'];failed=self.sql(f"INSERT INTO webhook_deliveries(webhook_id,payload,status) VALUES('{hid}','{{\"event\":\"test\"}}','failed') RETURNING id").splitlines()[0]
  self.sql(f"INSERT INTO webhook_deliveries(webhook_id,payload,available_at) SELECT '{hid}','{{\"event\":\"test\"}}',now()+interval '1 day' FROM generate_series(1,1000)")
  self.call('/api/v1/webhooks/'+hid+'/test','POST',status=404);self.call('/api/v1/webhooks/'+hid+'/deliveries/'+failed+'/retry','POST',status=400)
  self.upload();listing=self.call('/api/v1/webhooks');self.assertEqual(listing['webhooks'][0]['pending'],1000);self.assertEqual(listing['webhooks'][0]['dropped'],1)
  export=self.call('/api/v1/account/export');self.assertEqual(export['records']['webhooks'][0]['id'],hid);self.assertEqual(len(export['records']['webhook_deliveries']),1001);self.assertIn('notifications',export['records']);self.assertNotIn(hook['secret'],json.dumps(export));self.assertNotIn('url_cipher',json.dumps(export));self.assertNotIn(self.path,json.dumps(export))
  self.call('/api/v1/webhooks/'+hid,'PATCH',{'enabled':False});self.assertEqual(self.call('/api/v1/webhooks')['webhooks'][0]['pending'],0)
 def test_08_disable_does_not_deadlock_with_an_inflight_upload(self):
  hook=self.hook();cmd=['docker','compose','-p','luma-test','-f','compose.yaml','-f','compose.test.yaml','exec','-T','postgres','psql','-U','luma','-d','luma','-At','-v','ON_ERROR_STOP=1']
  process=subprocess.Popen(cmd,cwd=ROOT,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
  process.stdin.write(f"BEGIN;\nSELECT id FROM users WHERE id='{self.owner}' FOR UPDATE;\nSELECT pg_sleep(1);\nINSERT INTO events(owner_id,kind,detail) VALUES('{self.owner}','upload','Concurrent webhook lifecycle fixture');\nCOMMIT;\n");process.stdin.close()
  self.assertEqual(process.stdout.readline().strip(),'BEGIN');self.assertEqual(process.stdout.readline().strip(),self.owner)
  self.call('/api/v1/webhooks/'+hook['id'],'PATCH',{'enabled':False});process.wait(timeout=10);self.assertEqual(process.returncode,0,process.stderr.read());process.stdout.close();process.stderr.close();self.assertEqual(self.call('/api/v1/webhooks')['webhooks'][0]['pending'],0)
if __name__=='__main__':unittest.main(verbosity=2)
