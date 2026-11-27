"""Offline integrity, real MinIO migration, remote-object backup and fresh restore.

Requires the built luma-api/luma-web images, Pillow and boto3. Uses only the
dedicated luma-storage-test/luma-restore-test projects and localhost test ports.
"""
import hashlib, io, json, os, pathlib, secrets, shlex, subprocess, sys, tarfile, time, unittest
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / '.data/storage-test-python'))
import boto3
os.environ['TEST_API_URL']='http://localhost:18081'
os.environ['TEST_ORIGIN']='http://localhost:13002'
from integration import Client, ROOT
from PIL import Image

class Storage(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.env=os.environ.copy();cls.env.update({'COMPOSE_FILE':'compose.yaml:compose.storage-test.yaml','COMPOSE_PROJECT_NAME':'luma-storage-test','COMPOSE_PROFILES':'s3','MINIO_ROOT_USER':'luma-'+secrets.token_hex(8),'MINIO_ROOT_PASSWORD':secrets.token_urlsafe(32),'AWS_BUCKET':'luma-fixture','AWS_REGION':'us-east-1','AWS_ENDPOINT':'http://minio:9000','AWS_ALLOW_HTTP':'true'})
  cls.addClassCleanup(cls.cleanup)
  cls.env['AWS_ACCESS_KEY_ID']=cls.env['MINIO_ROOT_USER'];cls.env['AWS_SECRET_ACCESS_KEY']=cls.env['MINIO_ROOT_PASSWORD']
  cls.creds={'name':'Storage fixture','email':'storage-'+secrets.token_hex(5)+'@example.test','password':secrets.token_urlsafe(30)}
  cls.backup=ROOT/'.data'/('storage-backup-'+secrets.token_hex(6))
  cls.compose('up','-d','--no-build','postgres','redis','api','worker','minio','web')
  cls.wait();cls.client=Client();cls.anon=Client()
  key=cls.compose('exec','-T','api','cat','/data/setup-key',capture_output=True,text=True).stdout.strip()
  status,result,_=cls.client.request('/api/v1/auth/setup','POST',{**cls.creds,'setup_token':key});assert status==200,result
  cls.s3=boto3.client('s3',endpoint_url='http://localhost:19000',aws_access_key_id=cls.env['AWS_ACCESS_KEY_ID'],aws_secret_access_key=cls.env['AWS_SECRET_ACCESS_KEY'],region_name='us-east-1')
  cls.s3.create_bucket(Bucket='luma-fixture')
 @classmethod
 def compose(cls,*args,**kwargs):return subprocess.run(['docker','compose',*args],cwd=ROOT,env=kwargs.pop('env',cls.env),check=kwargs.pop('check',True),**kwargs)
 @classmethod
 def wait(cls):
  for _ in range(90):
   try:
    if Client().request('/api/v1/health')[0]==200:return
   except Exception:pass
   time.sleep(1)
  raise RuntimeError('Isolated storage API did not start.')
 @classmethod
 def cleanup(cls):
  if os.environ.get('LUMA_KEEP_STORAGE_TEST')=='true':
   print('Keeping only the isolated storage fixtures for diagnosis.');return
  # These are test-owned projects; never target the user's main/test deployment.
  for project in ('luma-storage-test','luma-restore-test'):
   cls.env['COMPOSE_PROJECT_NAME']=project
   cls.compose('down','--volumes','--remove-orphans',stdout=subprocess.DEVNULL)
 def call(self,path,method='GET',data=None,status=200,client=None,raw=False):
  s,r,_=(client or self.client).request(path,method,data,raw=raw);self.assertEqual(s,status,r);return r
 def cli(self,*args,env=None,success=True):
  options=[]
  for key in (env or {}):options+=['-e',key]
  result=self.compose('run','--rm','--no-deps','-T',*options,'api','storage',*args,env={**self.env,**(env or {})},check=False,capture_output=True,text=True)
  self.assertEqual(result.returncode==0,success,result.stdout+result.stderr);return result.stdout
 def sql(self,query):return self.compose('exec','-T','postgres','psql','-U','luma','-d','luma','-Atc',query,capture_output=True,text=True).stdout.strip()
 def shell(self,command,data=None):return self.compose('run','--rm','--no-deps','-T','--entrypoint','sh','api','-ec',command,input=data,capture_output=True)
 def test_complete_storage_lifecycle(self):
  s,im,_=self.client.upload(visibility='unlisted');self.assertEqual(s,200,im);path='/i/'+im['id']+'.png';original=self.call(path,raw=True)
  s,private,_=self.client.upload(visibility='private');self.assertEqual(s,200,private)
  data=io.BytesIO();Image.new('RGB',(80,60),(5,190,30)).save(data,'PNG');s,version,_=self.client.upload(data=data.getvalue(),endpoint='/api/v1/images/'+im['id']+'/versions');self.assertEqual(s,200,version)
  collected=self.call('/api/v1/requests','POST',{'title':'Encrypted key survives restore','expires_hours':24,'max_files':10,'max_file_bytes':1048576,'max_total_bytes':10485760})
  link=self.call('/api/v1/requests/'+collected['id']+'/link')['url']
  key=self.sql("SELECT storage_key FROM images WHERE id='"+im['id']+"'");owner=key.split('/')[0]
  # Real running processes prevent unsafe offline commands.
  self.cli('check',success=False);self.compose('stop','api','worker')
  self.assertIn('"failures":0',self.cli('check'))
  object_path='/data/objects/'+key
  self.shell('printf broken > '+shlex.quote(object_path));self.cli('check',success=False)
  self.shell('cat > '+shlex.quote(object_path),original);self.assertIn('"failures":0',self.cli('check'))
  old=owner+'/'+'b'*64+'.png';fresh=owner+'/'+'c'*64+'.png'
  self.shell('printf old > '+shlex.quote('/data/objects/'+old)+'; touch -d "3 days ago" '+shlex.quote('/data/objects/'+old)+'; printf fresh > '+shlex.quote('/data/objects/'+fresh)+'; printf foreign > /data/objects/unrelated.txt')
  self.assertIn(old,self.cli('orphans'));self.assertIn('"deleted":0',self.cli('gc'));self.assertIn('"deleted":1',self.cli('gc','--apply'))
  self.shell('test -f '+shlex.quote('/data/objects/'+fresh)+'; test -f /data/objects/unrelated.txt; test ! -f '+shlex.quote('/data/objects/'+old))
  target={'MIGRATION_PROVIDER':'s3',**{'MIGRATION_'+k:v for k,v in self.env.items()if k.startswith('AWS_')}}
  self.cli('copy',env=target);self.cli('copy',env=target)
  self.assertEqual(self.s3.get_object(Bucket='luma-fixture',Key=key)['Body'].read(),original)
  # Refuse to overwrite an already-present destination object with different bytes.
  self.s3.put_object(Bucket='luma-fixture',Key=key,Body=b'corrupt');self.cli('copy',env=target,success=False);self.s3.put_object(Bucket='luma-fixture',Key=key,Body=original)
  override=ROOT/'.data/storage-s3-test.yaml';override.write_text("services:\n  api:\n    environment:\n      STORAGE_PROVIDER: s3\n      STORAGE_DEDUPLICATION: none\n  worker:\n    environment:\n      STORAGE_PROVIDER: s3\n      STORAGE_DEDUPLICATION: none\n")
  self.env['COMPOSE_FILE']='compose.yaml:compose.storage-test.yaml:.data/storage-s3-test.yaml'
  self.compose('up','-d','--no-build','api','worker');self.wait()
  self.assertEqual(self.call(path,client=self.anon,raw=True),original);self.call('/i/'+private['id']+'.png',client=self.anon,status=404)
  self.assertTrue(self.call('/i/'+im['id']+'.gif',raw=True).startswith(b'GIF'))
  s,new,_=self.client.upload(visibility='unlisted');self.assertEqual(s,200,new);newkey=self.sql("SELECT storage_key FROM images WHERE id='"+new['id']+"'");self.assertNotEqual(key,newkey);self.assertEqual(len(newkey.split('/')),3)
  self.assertEqual(self.s3.get_object(Bucket='luma-fixture',Key=newkey)['Body'].read(),original)
  # The same ingress boundary fails closed on detection and scanner errors.
  scanner=ROOT/'.data/storage-scan-test.yaml';scanner.write_text('services:\n  api:\n    environment:\n      CLAMAV_ADDRESS: scanner-fixture:3310\n')
  self.env['COMPOSE_FILE']+=':.data/storage-scan-test.yaml'
  self.compose('up','-d','--no-build','scanner-fixture','api');self.wait()
  for suffix,status in [(b'LUMA-SCANNER-TEST-BLOCK',415),(b'LUMA-SCANNER-TEST-ERROR',503),(b'',200)]:
   s,result,_=self.client.upload(data=original+suffix);self.assertEqual(s,status,result)
  # Backup downloads S3 originals and versions and includes the encryption key.
  subprocess.run(['sh','scripts/backup.sh',str(self.backup)],cwd=ROOT,env=self.env,check=True)
  subprocess.run(['python','scripts/storage-backup.py','verify',str(self.backup)],cwd=ROOT,env=self.env,check=True)
  with tarfile.open(self.backup/'media.tar.gz')as archive:
   self.assertEqual(archive.extractfile('objects/'+key).read(),original)
   self.assertEqual(len(archive.extractfile('auth-key').read().strip()),64)
  # Encrypt a complete backup into the real S3 service, read-check and restore it.
  restic=ROOT/'.data/bin/restic';self.assertTrue(restic.is_file(),'Install the restic test executable at .data/bin/restic.')
  self.s3.create_bucket(Bucket='luma-restic')
  password=ROOT/'.data'/('restic-password-'+secrets.token_hex(6))
  descriptor=os.open(password,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
  with os.fdopen(descriptor,'w')as stream:stream.write(secrets.token_urlsafe(40))
  remote_env={**self.env,'PATH':str(restic.parent)+os.pathsep+self.env.get('PATH',''),'RESTIC_REPOSITORY':'s3:http://localhost:19000/luma-restic','RESTIC_PASSWORD_FILE':str(password)}
  remote_backup=self.backup.with_name(self.backup.name+'-remote');restored=self.backup.with_name(self.backup.name+'-restic-restore')
  subprocess.run([str(restic),'init'],env=remote_env,check=True)
  subprocess.run(['sh','scripts/backup-remote.sh',str(remote_backup)],cwd=ROOT,env=remote_env,check=True)
  subprocess.run([str(restic),'check','--read-data'],env=remote_env,check=True)
  subprocess.run([str(restic),'restore','latest','--target',str(restored)],env=remote_env,check=True)
  dumps=list(restored.rglob('database.dump'));self.assertEqual(len(dumps),1);self.assertEqual(hashlib.sha256(dumps[0].read_bytes()).digest(),hashlib.sha256((remote_backup/'database.dump').read_bytes()).digest())
  self.compose('stop','api','worker','web')
  self.env['COMPOSE_PROJECT_NAME']='luma-restore-test';self.env['COMPOSE_FILE']='compose.yaml:compose.storage-test.yaml'
  subprocess.run(['sh','scripts/restore.sh',str(self.backup)],cwd=ROOT,env=self.env,check=True);self.wait()
  self.assertEqual(self.call(path,client=self.anon,raw=True),original);self.call('/i/'+private['id']+'.png',client=self.anon,status=404)
  self.assertEqual(self.call('/api/v1/requests/'+collected['id']+'/link')['url'],link)
  self.assertEqual(len(self.call('/api/v1/images/'+im['id']+'/versions')),1)
  result=subprocess.run(['sh','scripts/restore.sh',str(self.backup)],cwd=ROOT,env=self.env,capture_output=True,text=True);self.assertNotEqual(result.returncode,0);self.assertIn('initialized database',result.stderr)
  self.assertEqual(self.call(path,raw=True),original)
  # Storage leases must never collide with ordinary account-deletion locks.
  member_creds={'name':'Deletion fixture','email':'delete-'+secrets.token_hex(6)+'@example.test','password':secrets.token_urlsafe(30),'role':'user'}
  self.call('/api/v1/admin/users','POST',member_creds);member=Client();self.call('/api/v1/auth/login','POST',member_creds,client=member);self.call('/api/v1/account','DELETE',{'confirmation':member_creds['email'],'password':member_creds['password']},client=member)
if __name__=='__main__':unittest.main(verbosity=2)
